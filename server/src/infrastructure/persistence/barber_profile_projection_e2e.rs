use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        ports::{
            barber_profile_repository::BarberProfileRepository,
            location_resolver::{
                LocationResolver, LocationResolverError, LocationSuggestion, ResolvedLocation,
                ResolvedMobileServiceArea,
            },
        },
        services::mobile_service_area_catalog::{
            MobileServiceAreaCatalogService, geographic_area_id_for_osm,
        },
    },
    cqrs::create_barber_profile_cqrs,
    domain::{barber_profile::aggregate::barber_profile_id_for_user, errors::UserDomainError},
    infrastructure::persistence::{
        pg_barber_profile_repository::PgBarberProfileRepository,
        pg_geographic_area_repository::PgGeographicAreaRepository,
    },
};

struct StaticMobileAreaResolver {
    areas: Vec<ResolvedMobileServiceArea>,
}

#[async_trait::async_trait]
impl LocationResolver for StaticMobileAreaResolver {
    async fn reverse(
        &self,
        _latitude: f64,
        _longitude: f64,
    ) -> Result<Option<ResolvedLocation>, LocationResolverError> {
        Ok(None)
    }

    async fn search(
        &self,
        _query: &str,
        _country_code_hint: Option<&str>,
    ) -> Result<Vec<LocationSuggestion>, LocationResolverError> {
        Ok(Vec::new())
    }

    async fn resolve_mobile_service_area(
        &self,
        osm_type: &str,
        osm_id: i64,
    ) -> Result<Option<ResolvedMobileServiceArea>, LocationResolverError> {
        Ok(self
            .areas
            .iter()
            .find(|area| area.osm_type.eq_ignore_ascii_case(osm_type) && area.osm_id == osm_id)
            .cloned())
    }
}

#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL database in TEST_DATABASE_URL"]
async fn barber_profile_cqrs_projects_onboarding_and_retains_its_event_history() {
    let database_url = std::env::var("TEST_DATABASE_URL")
        .expect("set TEST_DATABASE_URL to a dedicated PostgreSQL test database");
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&database_url)
        .await
        .expect("connect to TEST_DATABASE_URL");

    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("apply the complete migration sequence to the test database");

    let owner_user_id = Uuid::new_v4();
    let osm_id = ((Uuid::new_v4().as_u128() % 8_000_000_000_000_000_000_u128) as i64) + 1;
    let overlap_osm_id = osm_id + 1;
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', 'Barber Profile E2E Owner')
        "#,
    )
    .bind(owner_user_id)
    .bind(format!("barber-profile-{owner_user_id}@example.test"))
    .execute(&pool)
    .await
    .expect("seed profile owner account");

    // Fail the final audit write once to prove that the profile projection
    // and its timeline roll back together while the source event is retained.
    sqlx::query("DROP TRIGGER IF EXISTS test_barber_profile_projection_failure ON barber_profile_audit_events")
        .execute(&pool)
        .await
        .expect("remove any leftover test trigger");
    sqlx::query("DROP FUNCTION IF EXISTS test_barber_profile_projection_failure_fn()")
        .execute(&pool)
        .await
        .expect("remove any leftover test trigger function");
    sqlx::query(
        r#"
        CREATE FUNCTION test_barber_profile_projection_failure_fn()
        RETURNS trigger
        LANGUAGE plpgsql
        AS $$
        BEGIN
            IF NEW.event_type = 'BarberProfileCreated' THEN
                RAISE EXCEPTION 'intentional BarberProfile audit failure for E2E test';
            END IF;
            RETURN NEW;
        END;
        $$
        "#,
    )
    .execute(&pool)
    .await
    .expect("create profile projection failure function");
    sqlx::query(
        r#"
        CREATE TRIGGER test_barber_profile_projection_failure
        BEFORE INSERT ON barber_profile_audit_events
        FOR EACH ROW EXECUTE FUNCTION test_barber_profile_projection_failure_fn()
        "#,
    )
    .execute(&pool)
    .await
    .expect("create profile projection failure trigger");

    let repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let area_resolver: Arc<dyn LocationResolver> = Arc::new(StaticMobileAreaResolver {
        areas: vec![
            ResolvedMobileServiceArea {
                osm_type: "relation".to_string(),
                osm_id,
                display_name: "E2E Municipality".to_string(),
                country_code: Some("dz".to_string()),
                feature_class: "boundary".to_string(),
                feature_type: "administrative".to_string(),
                admin_level: Some("8".to_string()),
                geometry: serde_json::json!({
                    "type": "Polygon",
                    "coordinates": [[
                        [3.0, 36.0],
                        [3.1, 36.0],
                        [3.1, 36.1],
                        [3.0, 36.1],
                        [3.0, 36.0]
                    ]]
                }),
            },
            ResolvedMobileServiceArea {
                osm_type: "relation".to_string(),
                osm_id: overlap_osm_id,
                display_name: "E2E Overlap Municipality".to_string(),
                country_code: Some("dz".to_string()),
                feature_class: "boundary".to_string(),
                feature_type: "administrative".to_string(),
                admin_level: Some("8".to_string()),
                geometry: serde_json::json!({
                    "type": "Polygon",
                    "coordinates": [[
                        [3.05, 36.05],
                        [3.15, 36.05],
                        [3.15, 36.15],
                        [3.05, 36.15],
                        [3.05, 36.05]
                    ]]
                }),
            },
        ],
    });
    let mobile_service_area_catalog = Arc::new(MobileServiceAreaCatalogService::new(
        Some(area_resolver),
        Arc::new(PgGeographicAreaRepository::new(pool.clone())),
    ));
    let app = BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        repository,
        mobile_service_area_catalog,
    );
    let barber_id = barber_profile_id_for_user(owner_user_id);

    let failed_create = app
        .create_profile(
            owner_user_id,
            "  Event Sourced Barber  ".to_string(),
            vec!["fades_and_tapers".to_string(), "beard_grooming".to_string()],
        )
        .await;
    assert!(matches!(
        failed_create,
        Err(crate::application::error::AppError::Unavailable {
            dependency: "barber_profile_projection",
            ..
        })
    ));

    let partial_rows: (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            (SELECT COUNT(*) FROM barber_profiles WHERE barber_id = $1),
            (SELECT COUNT(*) FROM barber_profile_audit_events WHERE barber_id = $1)
        "#,
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("verify profile and audit projection rolled back together");
    assert_eq!(partial_rows, (0, 0));

    let source_event_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1",
    )
    .bind(barber_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("verify BarberProfile source event survived projection failure");
    assert_eq!(source_event_count, 1);

    sqlx::query("DROP TRIGGER IF EXISTS test_barber_profile_projection_failure ON barber_profile_audit_events")
        .execute(&pool)
        .await
        .expect("drop profile projection failure trigger");
    sqlx::query("DROP FUNCTION IF EXISTS test_barber_profile_projection_failure_fn()")
        .execute(&pool)
        .await
        .expect("drop profile projection failure function");

    let profile = app
        .get_owned_profile(owner_user_id)
        .await
        .expect("retry-on-access repairs the profile projection")
        .expect("replayed event creates the canonical profile");

    assert_eq!(profile.barber_id, barber_id);
    assert_eq!(profile.display_name, "Event Sourced Barber");
    assert_eq!(profile.specialties, ["fades_and_tapers", "beard_grooming"]);
    assert!(profile.is_listed);

    let stored_owner: Uuid =
        sqlx::query_scalar("SELECT user_id FROM barber_profiles WHERE barber_id = $1")
            .bind(barber_id)
            .fetch_one(&pool)
            .await
            .expect("read account owner from barber profile projection");
    assert_eq!(stored_owner, owner_user_id);

    let event_rows: (i64, String, String) = sqlx::query_as(
        r#"
        SELECT COUNT(*)::BIGINT, MIN(event_type), MIN(aggregate_type)
        FROM events
        WHERE aggregate_id = $1 AND aggregate_type = 'BarberProfile'
        "#,
    )
    .bind(barber_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read persisted BarberProfile event stream");
    assert_eq!(
        event_rows,
        (
            1,
            "BarberProfileCreated".to_string(),
            "BarberProfile".to_string()
        )
    );

    let audit_row: (i64, String, Uuid, String) = sqlx::query_as(
        r#"
        SELECT event_sequence, event_type, actor_user_id, event_payload->'BarberProfileCreated'->>'display_name'
        FROM barber_profile_audit_events
        WHERE barber_id = $1
        "#,
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("read projected barber profile audit timeline");
    assert_eq!(
        audit_row,
        (
            1,
            "BarberProfileCreated".to_string(),
            owner_user_id,
            "Event Sourced Barber".to_string()
        )
    );

    assert_eq!(
        app.get_owner_user_id_for_barber(barber_id)
            .await
            .expect("resolve shop integration through the canonical profile projection"),
        Some(owner_user_id)
    );

    let duplicate = app
        .create_profile(
            owner_user_id,
            "Another Name".to_string(),
            vec!["haircutting".to_string()],
        )
        .await;
    assert!(matches!(
        duplicate,
        Err(crate::application::error::AppError::User(
            UserDomainError::ProfileAlreadyExists
        ))
    ));

    let user_id_is_required: bool = sqlx::query_scalar(
        r#"
        SELECT is_nullable = 'NO'
        FROM information_schema.columns
        WHERE table_schema = current_schema()
          AND table_name = 'barber_profiles'
          AND column_name = 'user_id'
        "#,
    )
    .fetch_one(&pool)
    .await
    .expect("inspect barber profile ownership constraint");
    assert!(user_id_is_required);

    // Exercise the complete owner-scoped application path. The test
    // resolver returns a server-owned GeoJSON boundary for the selected OSM
    // identity; the client never supplies geometry.
    let area_id = geographic_area_id_for_osm("relation", osm_id);
    let overlap_area_id = geographic_area_id_for_osm("relation", overlap_osm_id);
    let selected_osm_areas = vec![
        ("relation".to_string(), osm_id),
        ("relation".to_string(), overlap_osm_id),
    ];
    // Inject one failure during the MobileServiceAreasSet projection.
    // The event must remain committed while the relation/audit transaction
    // rolls back; the next owner-scoped read must replay it successfully.
    sqlx::query(
        "DROP TRIGGER IF EXISTS test_mobile_area_projection_failure ON barber_profile_audit_events",
    )
    .execute(&pool)
    .await
    .expect("remove any leftover mobile-area projection failure trigger");
    sqlx::query("DROP FUNCTION IF EXISTS test_mobile_area_projection_failure_fn()")
        .execute(&pool)
        .await
        .expect("remove any leftover mobile-area projection failure function");
    sqlx::query(
        r#"
        CREATE FUNCTION test_mobile_area_projection_failure_fn()
        RETURNS trigger
        LANGUAGE plpgsql
        AS $mobile_area_failure$
        BEGIN
            IF NEW.event_type = 'MobileServiceAreasSet' THEN
                RAISE EXCEPTION 'intentional mobile-area audit failure for E2E test';
            END IF;
            RETURN NEW;
        END;
        $mobile_area_failure$
        "#,
    )
    .execute(&pool)
    .await
    .expect("create mobile-area projection failure function");
    sqlx::query(
        r#"
        CREATE TRIGGER test_mobile_area_projection_failure
        BEFORE INSERT ON barber_profile_audit_events
        FOR EACH ROW EXECUTE FUNCTION test_mobile_area_projection_failure_fn()
        "#,
    )
    .execute(&pool)
    .await
    .expect("create mobile-area projection failure trigger");

    let failed_selection = app
        .set_owned_mobile_service_areas(owner_user_id, selected_osm_areas.clone())
        .await;
    assert!(matches!(
        failed_selection,
        Err(crate::application::error::AppError::Unavailable {
            dependency: "barber_profile_projection",
            ..
        })
    ));

    let failed_projection_rows: (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            (SELECT COUNT(*) FROM barber_mobile_service_areas WHERE barber_id = $1),
            (SELECT COUNT(*) FROM barber_profile_audit_events WHERE barber_id = $1)
        "#,
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("verify failed mobile-area projection rolled back");
    assert_eq!(failed_projection_rows, (0, 1));

    let source_events_after_failure: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1",
    )
    .bind(barber_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("verify mobile-area source event survived projection failure");
    assert_eq!(source_events_after_failure, 2);

    sqlx::query(
        "DROP TRIGGER IF EXISTS test_mobile_area_projection_failure ON barber_profile_audit_events",
    )
    .execute(&pool)
    .await
    .expect("drop mobile-area projection failure trigger");
    sqlx::query("DROP FUNCTION IF EXISTS test_mobile_area_projection_failure_fn()")
        .execute(&pool)
        .await
        .expect("drop mobile-area projection failure function");

    let first_selection = app
        .list_owned_mobile_service_areas(owner_user_id)
        .await
        .expect("owner-scoped read replays the committed mobile-area event");
    assert_eq!(first_selection.len(), 2);
    assert!(first_selection.iter().any(|area| area.area_id == area_id));
    assert!(
        first_selection
            .iter()
            .any(|area| area.area_id == overlap_area_id)
    );

    let profile_cqrs = create_barber_profile_cqrs(pool.clone());
    let selected_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM barber_mobile_service_areas WHERE barber_id = $1",
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("count selected mobile service areas");
    assert_eq!(selected_count, 2);

    let listed_areas = app
        .list_owned_mobile_service_areas(owner_user_id)
        .await
        .expect("list the authenticated owner's selected areas");
    assert_eq!(listed_areas.len(), 2);
    assert!(listed_areas.iter().any(|area| area.area_id == area_id));
    assert!(
        listed_areas
            .iter()
            .any(|area| area.area_id == overlap_area_id)
    );

    // PostGIS is authoritative for point coverage; no centroid or customer
    // search radius is substituted for this polygon.
    let (covering_areas, outside_areas): (i64, i64) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*) FILTER (
                WHERE ST_Covers(boundary, ST_SetSRID(ST_MakePoint(3.075, 36.075), 4326))
            )::BIGINT,
            COUNT(*) FILTER (
                WHERE ST_Covers(boundary, ST_SetSRID(ST_MakePoint(4.0, 37.0), 4326))
            )::BIGINT
        FROM geographic_areas
        WHERE area_id = ANY($1)
        "#,
    )
    .bind(vec![area_id, overlap_area_id])
    .fetch_one(&pool)
    .await
    .expect("test PostGIS point-in-polygon coverage and overlap");
    assert_eq!(covering_areas, 2);
    assert_eq!(outside_areas, 0);

    // A second barber can select the same shared catalogue area without
    // creating a duplicate boundary record.
    let second_user_id = Uuid::new_v4();
    let second_barber_id = barber_profile_id_for_user(second_user_id);
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', 'Second Barber Profile E2E Owner')
        "#,
    )
    .bind(second_user_id)
    .bind(format!("barber-profile-{second_user_id}@example.test"))
    .execute(&pool)
    .await
    .expect("seed second profile owner account");
    app.create_profile(
        second_user_id,
        "Second E2E Barber".to_string(),
        vec!["fades_and_tapers".to_string()],
    )
    .await
    .expect("create second barber profile");
    let second_selection = app
        .set_owned_mobile_service_areas(second_user_id, vec![("relation".to_string(), osm_id)])
        .await
        .expect("select the shared area for a second barber");
    assert_eq!(second_selection.len(), 1);
    assert_eq!(second_selection[0].area_id, area_id);

    let catalogue_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM geographic_areas WHERE source = 'openstreetmap' AND osm_type = 'relation' AND osm_id = ANY($1)",
    )
    .bind(vec![osm_id, overlap_osm_id])
    .fetch_one(&pool)
    .await
    .expect("count canonical shared OSM areas");
    assert_eq!(catalogue_count, 2);

    let shared_selection_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM barber_mobile_service_areas WHERE area_id = ANY($1)",
    )
    .bind(vec![area_id, overlap_area_id])
    .fetch_one(&pool)
    .await
    .expect("count barbers selecting the shared areas");
    assert_eq!(shared_selection_count, 3);

    // Sending the same set again is a domain no-op, not a second event.
    app.set_owned_mobile_service_areas(owner_user_id, selected_osm_areas.clone())
        .await
        .expect("repeat identical mobile service area selection");
    let events_after_duplicate_set = profile_cqrs
        .load_events(&barber_id.to_string())
        .await
        .expect("read BarberProfile events after idempotent selection");
    assert_eq!(events_after_duplicate_set.len(), 2);
    assert!(matches!(
        &events_after_duplicate_set[1].payload,
        crate::domain::barber_profile::events::BarberProfileEvent::MobileServiceAreasSet { .. }
    ));

    // An empty set clears the mobile offer without affecting the profile or
    // any shop membership/branch-assignment data.
    app.set_owned_mobile_service_areas(owner_user_id, vec![])
        .await
        .expect("clear the owner's mobile service areas");

    let remaining_area_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM barber_mobile_service_areas WHERE barber_id = $1",
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("count remaining mobile service areas");
    assert_eq!(remaining_area_count, 0);

    assert!(
        app.list_owned_mobile_service_areas(owner_user_id)
            .await
            .expect("list cleared owner selection")
            .is_empty()
    );
    let second_barber_areas = app
        .list_owned_mobile_service_areas(second_user_id)
        .await
        .expect("second barber retains only their own selection");
    assert_eq!(second_barber_areas.len(), 1);
    assert_eq!(second_barber_areas[0].area_id, area_id);

    let unrelated_user = app.list_owned_mobile_service_areas(Uuid::new_v4()).await;
    assert!(matches!(
        unrelated_user,
        Err(crate::application::error::AppError::NotFound(
            crate::application::error::Resource::BarberProfile
        ))
    ));

    let latest_audit: (i64, String, Uuid) = sqlx::query_as(
        r#"
        SELECT event_sequence, event_type, actor_user_id
        FROM barber_profile_audit_events
        WHERE barber_id = $1
        ORDER BY event_sequence DESC
        LIMIT 1
        "#,
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("read mobile service area clear audit event");
    assert_eq!(
        latest_audit,
        (3, "MobileServiceAreasSet".to_string(), owner_user_id)
    );

    // Clean up both isolated E2E identities while retaining the production
    // rule that a profile cannot be detached from its owning account.
    let mut cleanup = pool.begin().await.expect("begin profile E2E cleanup");
    for profile_id in [barber_id, second_barber_id] {
        sqlx::query(
            "DELETE FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1",
        )
        .bind(profile_id.to_string())
        .execute(&mut *cleanup)
        .await
        .expect("delete profile event stream");
        sqlx::query("DELETE FROM barber_profile_audit_events WHERE barber_id = $1")
            .bind(profile_id)
            .execute(&mut *cleanup)
            .await
            .expect("delete profile audit timeline");
        sqlx::query("DELETE FROM barber_mobile_service_areas WHERE barber_id = $1")
            .bind(profile_id)
            .execute(&mut *cleanup)
            .await
            .expect("delete mobile area selection projection");
        sqlx::query("DELETE FROM barber_profiles WHERE barber_id = $1")
            .bind(profile_id)
            .execute(&mut *cleanup)
            .await
            .expect("delete profile projection");
    }
    sqlx::query("DELETE FROM geographic_areas WHERE area_id = ANY($1)")
        .bind(vec![area_id, overlap_area_id])
        .execute(&mut *cleanup)
        .await
        .expect("delete shared geographic areas");
    sqlx::query("DELETE FROM user_credentials WHERE user_id = ANY($1)")
        .bind(vec![owner_user_id, second_user_id])
        .execute(&mut *cleanup)
        .await
        .expect("delete test accounts");
    cleanup.commit().await.expect("commit profile E2E cleanup");
}
