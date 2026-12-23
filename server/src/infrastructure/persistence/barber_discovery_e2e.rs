use crate::{
    application::ports::barber_discovery_repository::{
        BarberDiscoveryRepository, BarberWorkArrangementRecord,
    },
    infrastructure::persistence::pg_barber_discovery_repository::PgBarberDiscoveryRepository,
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

const SEARCH_LATITUDE: f64 = 36.75;
const SEARCH_LONGITUDE: f64 = 3.05;

async fn seed_user(pool: &PgPool, user_id: Uuid) {
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', 'Barber Discovery E2E User')
        "#,
    )
    .bind(user_id)
    .bind(format!("barber-discovery-{user_id}@example.test"))
    .execute(pool)
    .await
    .expect("seed discovery user");
}

async fn seed_profile(pool: &PgPool, user_id: Uuid, barber_id: Uuid, listed: bool) {
    sqlx::query(
        r#"
        INSERT INTO barber_profiles (
            barber_id, user_id, display_name, specialties, is_listed
        )
        VALUES ($1, $2, $3, ARRAY['haircutting']::text[], $4)
        "#,
    )
    .bind(barber_id)
    .bind(user_id)
    .bind(format!("Discovery Barber {barber_id}"))
    .bind(listed)
    .execute(pool)
    .await
    .expect("seed canonical barber profile");
}

async fn seed_owner_shop(
    pool: &PgPool,
    owner_user_id: Uuid,
    shop_status: &str,
    public_visibility_enabled: bool,
    branch_status: &str,
    latitude: f64,
    longitude: f64,
    create_active_assignment: bool,
) {
    let now = chrono::Utc::now();
    let shop_id = Uuid::new_v4();
    let membership_id = Uuid::new_v4();
    let branch_id = Uuid::new_v4();
    let location_id = Uuid::new_v4();

    let mut tx = pool.begin().await.expect("begin shop fixture transaction");

    sqlx::query(
        r#"
        INSERT INTO shops (
            shop_id, owner_user_id, owner_membership_id, name, status,
            public_visibility_enabled, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $7)
        "#,
    )
    .bind(shop_id)
    .bind(owner_user_id)
    .bind(membership_id)
    .bind(format!("Discovery Shop {shop_id}"))
    .bind(shop_status)
    .bind(public_visibility_enabled)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed shop");

    sqlx::query(
        r#"
        INSERT INTO shop_memberships (
            membership_id, shop_id, user_id, membership_origin,
            membership_status, member_role, created_by_user_id,
            created_at, decided_at
        )
        VALUES ($1, $2, $3, 'owner_created', 'active', 'owner', $3, $4, $4)
        "#,
    )
    .bind(membership_id)
    .bind(shop_id)
    .bind(owner_user_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed active owner membership");

    sqlx::query(
        r#"
        INSERT INTO locations (location_id, name, address, location)
        VALUES (
            $1, 'Main branch', 'Main branch, test locality',
            ST_SetSRID(ST_MakePoint($2, $3), 4326)::geography
        )
        "#,
    )
    .bind(location_id)
    .bind(longitude)
    .bind(latitude)
    .execute(&mut *tx)
    .await
    .expect("seed branch location");

    sqlx::query(
        r#"
        INSERT INTO shop_branches (
            branch_id, shop_id, display_name, location_id, status, created_at, updated_at
        )
        VALUES ($1, $2, 'Main branch', $3, $4, $5, $5)
        "#,
    )
    .bind(branch_id)
    .bind(shop_id)
    .bind(location_id)
    .bind(branch_status)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed shop branch");

    if create_active_assignment {
        sqlx::query(
            r#"
            INSERT INTO shop_branch_assignments (
                assignment_id, shop_id, membership_id, branch_id,
                assignment_status, requested_at, decided_by_user_id, decided_at
            )
            VALUES ($1, $2, $3, $4, 'active', $5, $6, $5)
            "#,
        )
        .bind(Uuid::new_v4())
        .bind(shop_id)
        .bind(membership_id)
        .bind(branch_id)
        .bind(now)
        .bind(owner_user_id)
        .execute(&mut *tx)
        .await
        .expect("seed active branch assignment");
    }

    tx.commit().await.expect("commit owner shop fixture");
}

async fn seed_shop_with_terminated_member(
    pool: &PgPool,
    owner_user_id: Uuid,
    member_user_id: Uuid,
) {
    let now = chrono::Utc::now();
    let shop_id = Uuid::new_v4();
    let owner_membership_id = Uuid::new_v4();
    let member_membership_id = Uuid::new_v4();
    let branch_id = Uuid::new_v4();
    let location_id = Uuid::new_v4();

    let mut tx = pool
        .begin()
        .await
        .expect("begin terminated-membership fixture");

    sqlx::query(
        r#"
        INSERT INTO shops (
            shop_id, owner_user_id, owner_membership_id, name, status,
            public_visibility_enabled, created_at, updated_at
        )
        VALUES ($1, $2, $3, $4, 'published', TRUE, $5, $5)
        "#,
    )
    .bind(shop_id)
    .bind(owner_user_id)
    .bind(owner_membership_id)
    .bind(format!("Stale Membership Shop {shop_id}"))
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed shop for terminated member");

    sqlx::query(
        r#"
        INSERT INTO shop_memberships (
            membership_id, shop_id, user_id, membership_origin,
            membership_status, member_role, created_by_user_id,
            created_at, decided_at
        )
        VALUES ($1, $2, $3, 'owner_created', 'active', 'owner', $3, $4, $4)
        "#,
    )
    .bind(owner_membership_id)
    .bind(shop_id)
    .bind(owner_user_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed shop owner membership");

    sqlx::query(
        r#"
        INSERT INTO shop_memberships (
            membership_id, shop_id, user_id, membership_origin,
            membership_status, member_role, created_by_user_id,
            created_at, decided_at, ended_at
        )
        VALUES ($1, $2, $3, 'barber_request', 'terminated', 'barber', $4, $5, $5, $5)
        "#,
    )
    .bind(member_membership_id)
    .bind(shop_id)
    .bind(member_user_id)
    .bind(owner_user_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed terminated barber membership");

    sqlx::query(
        r#"
        INSERT INTO locations (location_id, name, address, location)
        VALUES (
            $1, 'Stale branch', 'Stale branch, test locality',
            ST_SetSRID(ST_MakePoint($2, $3), 4326)::geography
        )
        "#,
    )
    .bind(location_id)
    .bind(SEARCH_LONGITUDE)
    .bind(SEARCH_LATITUDE)
    .execute(&mut *tx)
    .await
    .expect("seed stale-member branch location");

    sqlx::query(
        r#"
        INSERT INTO shop_branches (
            branch_id, shop_id, display_name, location_id, status, created_at, updated_at
        )
        VALUES ($1, $2, 'Stale branch', $3, 'active', $4, $4)
        "#,
    )
    .bind(branch_id)
    .bind(shop_id)
    .bind(location_id)
    .bind(now)
    .execute(&mut *tx)
    .await
    .expect("seed stale-member branch");

    // Deliberately leave an active assignment behind a terminated membership.
    // Discovery must still reject it because membership is the current authority.
    sqlx::query(
        r#"
        INSERT INTO shop_branch_assignments (
            assignment_id, shop_id, membership_id, branch_id,
            assignment_status, requested_at, decided_by_user_id, decided_at
        )
        VALUES ($1, $2, $3, $4, 'active', $5, $6, $5)
        "#,
    )
    .bind(Uuid::new_v4())
    .bind(shop_id)
    .bind(member_membership_id)
    .bind(branch_id)
    .bind(now)
    .bind(owner_user_id)
    .execute(&mut *tx)
    .await
    .expect("seed stale active branch assignment");

    tx.commit()
        .await
        .expect("commit terminated-membership fixture");
}

async fn seed_mobile_area(pool: &PgPool, barber_ids: &[Uuid]) {
    let area_id = Uuid::new_v4();
    let osm_id = ((Uuid::new_v4().as_u128() % i64::MAX as u128) as i64) + 1;

    sqlx::query(
        r#"
        INSERT INTO geographic_areas (
            area_id, source, osm_type, osm_id, display_name, country_code,
            feature_class, feature_type, boundary
        )
        VALUES (
            $1, 'openstreetmap', 'relation', $2, 'Coverage locality', 'dz',
            'boundary', 'administrative',
            ST_Multi(ST_GeomFromText(
                'POLYGON((2.90 36.60, 3.20 36.60, 3.20 36.90, 2.90 36.90, 2.90 36.60))',
                4326
            ))
        )
        "#,
    )
    .bind(area_id)
    .bind(osm_id)
    .execute(pool)
    .await
    .expect("seed shared mobile service boundary");

    for barber_id in barber_ids {
        sqlx::query("INSERT INTO barber_mobile_service_areas (barber_id, area_id) VALUES ($1, $2)")
            .bind(barber_id)
            .bind(area_id)
            .execute(pool)
            .await
            .expect("select shared mobile service area for barber");
    }
}

/// Verifies that discovery combines active, visible shop branches with
/// barber-owned mobile polygons, deduplicates by barber identity, and never
/// fabricates a branch distance for a mobile-only result.
#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn unified_discovery_returns_eligible_shop_and_mobile_arrangements_once() {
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

    let dual_user = Uuid::new_v4();
    let dual_barber = Uuid::new_v4();
    let mobile_user = Uuid::new_v4();
    let mobile_barber = Uuid::new_v4();
    let out_of_radius_user = Uuid::new_v4();
    let out_of_radius_barber = Uuid::new_v4();
    let draft_user = Uuid::new_v4();
    let draft_barber = Uuid::new_v4();
    let private_user = Uuid::new_v4();
    let private_barber = Uuid::new_v4();
    let deactivated_user = Uuid::new_v4();
    let deactivated_barber = Uuid::new_v4();
    let stale_member_user = Uuid::new_v4();
    let stale_member_barber = Uuid::new_v4();
    let stale_shop_owner = Uuid::new_v4();
    let unlisted_user = Uuid::new_v4();
    let unlisted_barber = Uuid::new_v4();

    for user_id in [
        dual_user,
        mobile_user,
        out_of_radius_user,
        draft_user,
        private_user,
        deactivated_user,
        stale_member_user,
        stale_shop_owner,
        unlisted_user,
    ] {
        seed_user(&pool, user_id).await;
    }

    for (user_id, barber_id, listed) in [
        (dual_user, dual_barber, true),
        (mobile_user, mobile_barber, true),
        (out_of_radius_user, out_of_radius_barber, true),
        (draft_user, draft_barber, true),
        (private_user, private_barber, true),
        (deactivated_user, deactivated_barber, true),
        (stale_member_user, stale_member_barber, true),
        (unlisted_user, unlisted_barber, false),
    ] {
        seed_profile(&pool, user_id, barber_id, listed).await;
    }

    seed_owner_shop(
        &pool,
        dual_user,
        "published",
        true,
        "active",
        SEARCH_LATITUDE,
        SEARCH_LONGITUDE,
        true,
    )
    .await;
    seed_owner_shop(
        &pool,
        out_of_radius_user,
        "published",
        true,
        "active",
        SEARCH_LATITUDE + 0.08,
        SEARCH_LONGITUDE,
        true,
    )
    .await;
    seed_owner_shop(
        &pool,
        draft_user,
        "draft",
        true,
        "active",
        SEARCH_LATITUDE,
        SEARCH_LONGITUDE,
        true,
    )
    .await;
    seed_owner_shop(
        &pool,
        private_user,
        "published",
        false,
        "active",
        SEARCH_LATITUDE,
        SEARCH_LONGITUDE,
        true,
    )
    .await;
    seed_owner_shop(
        &pool,
        deactivated_user,
        "published",
        true,
        "deactivated",
        SEARCH_LATITUDE,
        SEARCH_LONGITUDE,
        true,
    )
    .await;
    seed_shop_with_terminated_member(&pool, stale_shop_owner, stale_member_user).await;

    seed_mobile_area(&pool, &[dual_barber, mobile_barber, unlisted_barber]).await;

    let repository = PgBarberDiscoveryRepository::new(pool.clone());
    let results = repository
        .search_nearby(SEARCH_LATITUDE, SEARCH_LONGITUDE, 3)
        .await
        .expect("run unified shop/mobile discovery query");

    assert_eq!(
        results.len(),
        2,
        "only the dual and mobile-only barbers qualify"
    );

    let dual = results
        .iter()
        .find(|barber| barber.barber_id == dual_barber)
        .expect("listed barber with both arrangements is returned");
    assert_eq!(dual.work_arrangements.len(), 2);
    assert!(dual.distance_km.is_some());
    assert_eq!(dual.location_name.as_deref(), Some("Main branch"));
    assert!(dual.work_arrangements.iter().any(|arrangement| matches!(
        arrangement,
        BarberWorkArrangementRecord::ShopBranch {
            shop_name,
            branch_name,
            ..
        } if shop_name.starts_with("Discovery Shop ") && branch_name == "Main branch"
    )));
    assert!(dual.work_arrangements.iter().any(|arrangement| matches!(
        arrangement,
        BarberWorkArrangementRecord::MobileServiceArea {
            area_name,
            country_code,
            ..
        } if area_name == "Coverage locality" && country_code.as_deref() == Some("dz")
    )));

    let mobile_only = results
        .iter()
        .find(|barber| barber.barber_id == mobile_barber)
        .expect("mobile-only barber is found by point-in-area matching");
    assert_eq!(mobile_only.work_arrangements.len(), 1);
    assert_eq!(mobile_only.distance_km, None);
    assert_eq!(mobile_only.location_name, None);
    assert!(matches!(
        mobile_only.work_arrangements.as_slice(),
        [BarberWorkArrangementRecord::MobileServiceArea { .. }]
    ));

    let mut returned_ids: Vec<Uuid> = results.iter().map(|barber| barber.barber_id).collect();
    returned_ids.sort_unstable();
    returned_ids.dedup();
    assert_eq!(
        returned_ids.len(),
        results.len(),
        "each barber appears once"
    );

    assert!(
        !results
            .iter()
            .any(|barber| barber.barber_id == out_of_radius_barber),
        "shop branches outside the requested radius are excluded"
    );
    assert!(
        !results
            .iter()
            .any(|barber| barber.barber_id == draft_barber),
        "draft shops are excluded"
    );
    assert!(
        !results
            .iter()
            .any(|barber| barber.barber_id == private_barber),
        "shops hidden from public discovery are excluded"
    );
    assert!(
        !results
            .iter()
            .any(|barber| barber.barber_id == deactivated_barber),
        "deactivated branches are excluded"
    );
    assert!(
        !results
            .iter()
            .any(|barber| barber.barber_id == stale_member_barber),
        "an active assignment cannot override a terminated membership"
    );
    assert!(
        !results
            .iter()
            .any(|barber| barber.barber_id == unlisted_barber),
        "unlisted profiles are excluded even when mobile coverage matches"
    );
}
