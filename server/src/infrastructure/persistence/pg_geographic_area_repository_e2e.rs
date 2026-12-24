use std::sync::Arc;

use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        ports::{
            barber_profile_repository::BarberProfileRepository,
            geographic_area_repository::{
                GeographicAreaRepository, GeographicAreaUpsert, OPEN_STREET_MAP_SOURCE,
            },
        },
        services::mobile_service_area_catalog::MobileServiceAreaCatalogService,
    },
    cqrs::create_barber_profile_cqrs,
    domain::barber_profile::aggregate::barber_profile_id_for_user,
    infrastructure::persistence::{
        pg_barber_profile_repository::PgBarberProfileRepository,
        pg_geographic_area_repository::PgGeographicAreaRepository,
    },
};

async fn seed_barber(pool: &PgPool, user_id: Uuid) -> Uuid {
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', 'Geographic Area E2E Barber')
        "#,
    )
    .bind(user_id)
    .bind(format!("geographic-area-{user_id}@example.test"))
    .execute(pool)
    .await
    .expect("seed test account");

    let repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let app = BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        repository,
        Arc::new(MobileServiceAreaCatalogService::new(
            None,
            Arc::new(PgGeographicAreaRepository::new(pool.clone())),
        )),
    );
    app.create_profile(
        user_id,
        "Geographic Area E2E Barber".to_string(),
        vec!["haircutting".to_string()],
    )
    .await
    .expect("create test profile through BarberProfileAggregate");

    barber_profile_id_for_user(user_id)
}

fn upsert_input(osm_id: i64, area_id: Uuid, geometry: serde_json::Value) -> GeographicAreaUpsert {
    GeographicAreaUpsert {
        area_id,
        source: OPEN_STREET_MAP_SOURCE.to_string(),
        osm_type: "relation".to_string(),
        osm_id,
        display_name: "Example Municipality".to_string(),
        country_code: Some("xy".to_string()),
        feature_class: "boundary".to_string(),
        feature_type: "administrative".to_string(),
        admin_level: Some("8".to_string()),
        boundary_geojson: geometry,
    }
}

#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn geographic_area_catalog_validates_normalizes_upserts_and_links_barber_profiles() {
    let database_url = std::env::var("TEST_DATABASE_URL")
        .expect("set TEST_DATABASE_URL to a dedicated PostgreSQL/PostGIS test database");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("connect to TEST_DATABASE_URL");

    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("apply the complete migration sequence to the test database");

    let user_id = Uuid::new_v4();
    let barber_id = seed_barber(&pool, user_id).await;
    let osm_id = ((Uuid::new_v4().as_u128() % 8_000_000_000_000_000_000_u128) as i64) + 1;
    let area_id =
        crate::application::services::mobile_service_area_catalog::geographic_area_id_for_osm(
            "relation", osm_id,
        );

    let repository = PgGeographicAreaRepository::new(pool.clone());
    let first = repository
        .upsert_area(upsert_input(
            osm_id,
            area_id,
            json!({
                "type": "Polygon",
                "coordinates": [[
                    [-3.0, 40.0],
                    [-2.9, 40.0],
                    [-2.9, 40.1],
                    [-3.0, 40.1],
                    [-3.0, 40.0]
                ]]
            }),
        ))
        .await
        .expect("upsert valid Polygon boundary")
        .expect("valid Polygon is accepted");
    assert_eq!(first.area_id, area_id);
    assert_eq!(first.source, OPEN_STREET_MAP_SOURCE);

    let geometry_facts: (String, i32, bool, i16) = sqlx::query_as(
        r#"
        SELECT
            ST_GeometryType(boundary),
            ST_SRID(boundary),
            ST_IsValid(boundary),
            ST_NDims(boundary)
        FROM geographic_areas
        WHERE area_id = $1
        "#,
    )
    .bind(area_id)
    .fetch_one(&pool)
    .await
    .expect("read normalized boundary facts");
    assert_eq!(geometry_facts.0, "ST_MultiPolygon");
    assert_eq!(geometry_facts.1, 4326);
    assert!(geometry_facts.2);
    assert_eq!(geometry_facts.3, 2);

    let refreshed = repository
        .upsert_area(upsert_input(
            osm_id,
            Uuid::new_v4(),
            json!({
                "type": "MultiPolygon",
                "coordinates": [[[
                    [-4.0, 41.0],
                    [-3.9, 41.0],
                    [-3.9, 41.1],
                    [-4.0, 41.1],
                    [-4.0, 41.0]
                ]]]
            }),
        ))
        .await
        .expect("refresh the same OSM object")
        .expect("valid MultiPolygon is accepted");
    assert_eq!(refreshed.area_id, area_id, "OSM identity is canonical");
    let stored_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM geographic_areas WHERE source = $1 AND osm_type = 'relation' AND osm_id = $2",
    )
    .bind(OPEN_STREET_MAP_SOURCE)
    .bind(osm_id)
    .fetch_one(&pool)
    .await
    .expect("count canonical OSM area records");
    assert_eq!(stored_count, 1);

    let rejected_invalid: Option<
        crate::application::ports::geographic_area_repository::GeographicAreaRecord,
    > = repository
        .upsert_area(upsert_input(
            osm_id + 1,
            Uuid::new_v4(),
            json!({
                "type": "Polygon",
                "coordinates": [[
                    [-3.0, 40.0],
                    [-2.9, 40.1],
                    [-2.9, 40.0],
                    [-3.0, 40.1],
                    [-3.0, 40.0]
                ]]
            }),
        ))
        .await
        .expect("invalid topology must be rejected without failing the query");
    assert!(rejected_invalid.is_none());

    let rejected_out_of_bounds = repository
        .upsert_area(upsert_input(
            osm_id + 2,
            Uuid::new_v4(),
            json!({
                "type": "Polygon",
                "coordinates": [[
                    [200.0, 40.0],
                    [201.0, 40.0],
                    [201.0, 41.0],
                    [200.0, 41.0],
                    [200.0, 40.0]
                ]]
            }),
        ))
        .await
        .expect("out-of-bounds geometry must be rejected without failing the query");
    assert!(rejected_out_of_bounds.is_none());

    sqlx::query("INSERT INTO barber_mobile_service_areas (barber_id, area_id) VALUES ($1, $2)")
        .bind(barber_id)
        .bind(area_id)
        .execute(&pool)
        .await
        .expect("associate the catalogued area with an owned barber profile");

    let duplicate_link =
        sqlx::query("INSERT INTO barber_mobile_service_areas (barber_id, area_id) VALUES ($1, $2)")
            .bind(barber_id)
            .bind(area_id)
            .execute(&pool)
            .await;
    assert!(
        duplicate_link.is_err(),
        "the same area cannot be linked twice to one barber"
    );

    let linked: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM barber_mobile_service_areas WHERE barber_id = $1 AND area_id = $2",
    )
    .bind(barber_id)
    .bind(area_id)
    .fetch_one(&pool)
    .await
    .expect("read barber-to-area relation");
    assert_eq!(linked, 1);

    // Keep the dedicated database reusable between manual E2E runs.
    let mut cleanup = pool.begin().await.expect("begin E2E cleanup");
    sqlx::query("DELETE FROM barber_mobile_service_areas WHERE barber_id = $1")
        .bind(barber_id)
        .execute(&mut *cleanup)
        .await
        .expect("remove test barber-area association");
    sqlx::query("DELETE FROM geographic_areas WHERE area_id = $1")
        .bind(area_id)
        .execute(&mut *cleanup)
        .await
        .expect("remove test catalogue entry");
    sqlx::query("DELETE FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1")
        .bind(barber_id.to_string())
        .execute(&mut *cleanup)
        .await
        .expect("remove test profile event stream");
    sqlx::query("DELETE FROM barber_profile_audit_events WHERE barber_id = $1")
        .bind(barber_id)
        .execute(&mut *cleanup)
        .await
        .expect("remove test profile audit projection");
    sqlx::query("DELETE FROM barber_profiles WHERE barber_id = $1")
        .bind(barber_id)
        .execute(&mut *cleanup)
        .await
        .expect("remove test profile projection");
    sqlx::query("DELETE FROM user_credentials WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *cleanup)
        .await
        .expect("remove test account");
    cleanup.commit().await.expect("commit E2E cleanup");
}
