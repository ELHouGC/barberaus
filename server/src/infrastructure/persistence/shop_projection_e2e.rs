use crate::{
    application::{
        error::{AppError, ConflictKind},
        ports::{barber_profile_repository::BarberProfileRepository, shop_repository::ShopRepository},
        shop_app::ShopApp,
    },
    cqrs::create_shop_cqrs,
    domain::shop::aggregate::{NewShopBranch, ShopCommand},
    infrastructure::persistence::{
        pg_barber_profile_repository::PgBarberProfileRepository,
        pg_shop_repository::PgShopRepository,
    },
};
use sqlx::{PgPool, postgres::PgPoolOptions};
use std::sync::Arc;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct ProjectedBranchRow {
    display_name: String,
    status: String,
    location_id: Uuid,
    longitude: f64,
    latitude: f64,
    srid: i32,
}

fn branch(
    display_name: &str,
    latitude: f64,
    longitude: f64,
) -> NewShopBranch {
    NewShopBranch {
        branch_id: Uuid::new_v4(),
        location_id: Uuid::new_v4(),
        display_name: display_name.to_string(),
        address: Some(format!("{display_name}, Algiers")),
        latitude,
        longitude,
        location_confirmed: true,
    }
}

async fn seed_owner(pool: &PgPool, owner_id: Uuid) {
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', 'Shop Projection E2E Owner')
        "#,
    )
    .bind(owner_id)
    .bind(format!("shop-projection-{owner_id}@example.test"))
    .execute(pool)
    .await
    .expect("seed test owner");
}

/// Exercises the real PostgreSQL event store, CQRS dispatch, relational
/// projection and PostGIS location writes. It also injects a failure at the
/// final audit insert to prove the preceding projection writes roll back as
/// one transaction, while the already-committed domain event remains stored.
#[tokio::test]
#[ignore = "requires a dedicated empty PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records() {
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

    let owner_id = Uuid::new_v4();
    seed_owner(&pool, owner_id).await;
    sqlx::query(
        r#"
        INSERT INTO barber_profiles (user_id, display_name, is_listed)
        VALUES ($1, 'Projection E2E Barber', TRUE)
        "#,
    )
    .bind(owner_id)
    .execute(&pool)
    .await
    .expect("seed the owner's barber profile required by ShopApp");

    let cqrs = create_shop_cqrs(pool.clone());
    let shop_id = Uuid::new_v4();
    let owner_membership_id = Uuid::new_v4();
    let first_branch = branch("Central", 36.7529, 3.0420);
    let second_branch = branch("West End", 36.7118, 3.1819);
    let first_location_id = first_branch.location_id;
    let second_location_id = second_branch.location_id;

    cqrs.execute(
        &shop_id.to_string(),
        ShopCommand::CreateShop {
            shop_id,
            owner_user_id: owner_id,
            owner_membership_id,
            name: "Projection E2E Studio".to_string(),
            description: Some("Verifies the complete shop projection".to_string()),
            first_branch,
        },
    )
    .await
    .expect("persist ShopCreated");

    cqrs.execute(
        &shop_id.to_string(),
        ShopCommand::AddBranch {
            actor_user_id: owner_id,
            branch: second_branch,
        },
    )
    .await
    .expect("persist ShopBranchAdded");

    let second_branch_id: Uuid = sqlx::query_scalar(
        "SELECT branch_id FROM shop_branches WHERE shop_id = $1 AND display_name = 'West End'",
    )
    .bind(shop_id)
    .fetch_one(&pool)
    .await
    .expect("project the second branch before changing its status");

    cqrs.execute(
        &shop_id.to_string(),
        ShopCommand::DeactivateBranch {
            actor_user_id: owner_id,
            branch_id: second_branch_id,
        },
    )
    .await
    .expect("persist ShopBranchDeactivated");

    cqrs.execute(
        &shop_id.to_string(),
        ShopCommand::ReactivateBranch {
            actor_user_id: owner_id,
            branch_id: second_branch_id,
        },
    )
    .await
    .expect("persist ShopBranchReactivated");

    let stored_event_types: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT event_type
        FROM events
        WHERE aggregate_type = 'Shop' AND aggregate_id = $1
        ORDER BY sequence
        "#,
    )
    .bind(shop_id.to_string())
    .fetch_all(&pool)
    .await
    .expect("read the persisted Shop event stream");

    assert_eq!(
        stored_event_types,
        vec![
            "ShopCreated",
            "ShopBranchAdded",
            "ShopBranchDeactivated",
            "ShopBranchReactivated"
        ]
    );

    let (shop_name, description, status): (String, Option<String>, String) =
        sqlx::query_as(
            "SELECT name, description, status FROM shops WHERE shop_id = $1",
        )
        .bind(shop_id)
        .fetch_one(&pool)
        .await
        .expect("project the shop row");
    assert_eq!(shop_name, "Projection E2E Studio");
    assert_eq!(
        description.as_deref(),
        Some("Verifies the complete shop projection")
    );
    assert_eq!(status, "draft");

    let (membership_user_id, membership_role, membership_status): (Uuid, String, String) =
        sqlx::query_as(
            r#"
            SELECT membership.user_id, membership.member_role, membership.membership_status
            FROM shops AS shop
            INNER JOIN shop_memberships AS membership
                ON membership.shop_id = shop.shop_id
               AND membership.membership_id = shop.owner_membership_id
            WHERE shop.shop_id = $1
            "#,
        )
        .bind(shop_id)
        .fetch_one(&pool)
        .await
        .expect("project the owner membership and its deferred foreign-key relationship");
    assert_eq!(membership_user_id, owner_id);
    assert_eq!(membership_role, "owner");
    assert_eq!(membership_status, "active");

    let projected_branches: Vec<ProjectedBranchRow> = sqlx::query_as(
        r#"
        SELECT
            branch.display_name,
            branch.status,
            location.location_id,
            ST_X(location.location::geometry) AS longitude,
            ST_Y(location.location::geometry) AS latitude,
            ST_SRID(location.location::geometry) AS srid
        FROM shop_branches AS branch
        INNER JOIN locations AS location ON location.location_id = branch.location_id
        WHERE branch.shop_id = $1
        ORDER BY branch.display_name
        "#,
    )
    .bind(shop_id)
    .fetch_all(&pool)
    .await
    .expect("project both branch rows and their canonical PostGIS locations");

    assert_eq!(projected_branches.len(), 2);
    assert_eq!(projected_branches[0].display_name, "Central");
    assert_eq!(projected_branches[0].status, "active");
    assert_eq!(projected_branches[0].location_id, first_location_id);
    assert_eq!(projected_branches[0].srid, 4326);
    assert!((projected_branches[0].longitude - 3.0420).abs() < 0.000001);
    assert!((projected_branches[0].latitude - 36.7529).abs() < 0.000001);

    assert_eq!(projected_branches[1].display_name, "West End");
    assert_eq!(projected_branches[1].status, "active");
    assert_eq!(projected_branches[1].location_id, second_location_id);
    assert_eq!(projected_branches[1].srid, 4326);
    assert!((projected_branches[1].longitude - 3.1819).abs() < 0.000001);
    assert!((projected_branches[1].latitude - 36.7118).abs() < 0.000001);

    let audit_events: Vec<(i64, String)> = sqlx::query_as(
        r#"
        SELECT event_sequence, event_type
        FROM shop_audit_events
        WHERE shop_id = $1
        ORDER BY event_sequence
        "#,
    )
    .bind(shop_id)
    .fetch_all(&pool)
    .await
    .expect("project all audit records");

    assert_eq!(
        audit_events
            .iter()
            .map(|(_, event_type)| event_type.as_str())
            .collect::<Vec<_>>(),
        vec![
            "ShopCreated",
            "ShopBranchAdded",
            "ShopBranchDeactivated",
            "ShopBranchReactivated"
        ]
    );
    for pair in audit_events.windows(2) {
        assert_eq!(pair[1].0, pair[0].0 + 1, "audit sequence must be contiguous");
    }

    // Force the last step of ShopCreated projection to fail. The location,
    // shop, membership and branch inserts must all roll back together.
    sqlx::query("DROP TRIGGER IF EXISTS test_shop_projection_failure ON shop_audit_events")
        .execute(&pool)
        .await
        .expect("remove a leftover test trigger");
    sqlx::query("DROP FUNCTION IF EXISTS test_shop_projection_failure_fn()")
        .execute(&pool)
        .await
        .expect("remove a leftover test trigger function");
    sqlx::query(
        r#"
        CREATE FUNCTION test_shop_projection_failure_fn()
        RETURNS trigger
        LANGUAGE plpgsql
        AS $$
        BEGIN
            IF NEW.event_type = 'ShopCreated'
               AND NEW.event_payload ->> 'name' LIKE 'E2E projection failure %' THEN
                RAISE EXCEPTION 'intentional shop projection failure for E2E test';
            END IF;
            RETURN NEW;
        END;
        $$
        "#,
    )
    .execute(&pool)
    .await
    .expect("create the test-only failure injection function");
    sqlx::query(
        r#"
        CREATE TRIGGER test_shop_projection_failure
        BEFORE INSERT ON shop_audit_events
        FOR EACH ROW EXECUTE FUNCTION test_shop_projection_failure_fn()
        "#,
    )
    .execute(&pool)
    .await
    .expect("create the test-only failure injection trigger");

    let idempotency_key = Uuid::new_v4();
    let failed_shop_id = Uuid::new_v5(&owner_id, idempotency_key.as_bytes());
    let failed_location_id = Uuid::new_v5(&failed_shop_id, b"first-location");
    let first_branch = NewShopBranch {
        branch_id: Uuid::new_v4(),
        location_id: Uuid::new_v4(),
        display_name: "Failure branch".to_string(),
        address: Some("Failure test, Algiers".to_string()),
        latitude: 36.7000,
        longitude: 3.1000,
        location_confirmed: true,
    };

    let shop_repository: Arc<dyn ShopRepository> =
        Arc::new(PgShopRepository::new(pool.clone()));
    let barber_profile_repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let shop_app = ShopApp::new(
        Arc::clone(&cqrs),
        shop_repository,
        barber_profile_repository,
    );

    let failed_attempt = shop_app
        .create_shop(
            owner_id,
            idempotency_key,
            format!("E2E projection failure {failed_shop_id}"),
            None,
            first_branch.clone(),
        )
        .await;
    assert!(matches!(
        failed_attempt,
        Err(AppError::Unavailable {
            dependency: "shop_projection",
            ..
        })
    ));

    let failed_event_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM events WHERE aggregate_type = 'Shop' AND aggregate_id = $1",
    )
    .bind(failed_shop_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read the committed event after the injected projection failure");
    assert_eq!(failed_event_count, 1);

    let partial_projection_counts: (i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            (SELECT COUNT(*) FROM shops WHERE shop_id = $1),
            (SELECT COUNT(*) FROM shop_memberships WHERE shop_id = $1),
            (SELECT COUNT(*) FROM shop_branches WHERE shop_id = $1),
            (SELECT COUNT(*) FROM locations WHERE location_id = $2),
            (SELECT COUNT(*) FROM shop_audit_events WHERE shop_id = $1)
        "#,
    )
    .bind(failed_shop_id)
    .bind(failed_location_id)
    .fetch_one(&pool)
    .await
    .expect("verify the projection transaction rolled back");
    assert_eq!(partial_projection_counts, (0, 0, 0, 0, 0));

    sqlx::query("DROP TRIGGER IF EXISTS test_shop_projection_failure ON shop_audit_events")
        .execute(&pool)
        .await
        .expect("drop the test-only failure trigger");
    sqlx::query("DROP FUNCTION IF EXISTS test_shop_projection_failure_fn()")
        .execute(&pool)
        .await
        .expect("drop the test-only failure injection function");

    // Retrying the same create request uses the same namespaced shop ID and
    // stable branch/location IDs, so it repairs the original event stream and
    // returns the original result rather than creating a second shop.
    let recovered = shop_app
        .create_shop(
            owner_id,
            idempotency_key,
            format!("E2E projection failure {failed_shop_id}"),
            None,
            first_branch.clone(),
        )
        .await
        .expect("retry should recover and return the original shop");
    let repeated = shop_app
        .create_shop(
            owner_id,
            idempotency_key,
            format!("E2E projection failure {failed_shop_id}"),
            None,
            first_branch.clone(),
        )
        .await
        .expect("a repeated identical create request should be idempotent");

    assert_eq!(recovered, repeated);
    assert_eq!(recovered.shop_id, failed_shop_id);
    assert_eq!(
        recovered.location_id,
        failed_location_id,
        "first branch location ID must remain stable across retries"
    );
    assert_eq!(
        recovered.branch_id,
        Uuid::new_v5(&failed_shop_id, b"first-branch")
    );

    let mismatched_retry = shop_app
        .create_shop(
            owner_id,
            idempotency_key,
            "Different payload".to_string(),
            None,
            first_branch,
        )
        .await;
    assert!(matches!(
        mismatched_retry,
        Err(AppError::Conflict(ConflictKind::IdempotencyKeyReused))
    ));

    let repaired_projection_counts: (i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"
        SELECT
            (SELECT COUNT(*) FROM shops WHERE shop_id = $1),
            (SELECT COUNT(*) FROM shop_memberships WHERE shop_id = $1),
            (SELECT COUNT(*) FROM shop_branches WHERE shop_id = $1),
            (SELECT COUNT(*) FROM locations WHERE location_id = $2),
            (SELECT COUNT(*) FROM shop_audit_events WHERE shop_id = $1)
        "#,
    )
    .bind(failed_shop_id)
    .bind(failed_location_id)
    .fetch_one(&pool)
    .await
    .expect("verify the failed projection was repaired exactly once");
    assert_eq!(repaired_projection_counts, (1, 1, 1, 1, 1));

    let failed_stream_event_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM events WHERE aggregate_type = 'Shop' AND aggregate_id = $1",
    )
    .bind(failed_shop_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("verify idempotent create did not append a duplicate event");
    assert_eq!(failed_stream_event_count, 1);

    // Keep the dedicated test database tidy between repeated runs.
    let shop_ids = vec![shop_id, failed_shop_id];
    let aggregate_ids = shop_ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    let location_ids = vec![first_location_id, second_location_id, failed_location_id];
    let mut cleanup = pool.begin().await.expect("begin test cleanup transaction");
    sqlx::query("DELETE FROM shop_audit_events WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test audit rows");
    sqlx::query("DELETE FROM shop_branches WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test branch rows");
    sqlx::query("DELETE FROM shop_memberships WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test membership rows");
    sqlx::query("DELETE FROM shops WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test shop rows");
    sqlx::query("DELETE FROM locations WHERE location_id = ANY($1)")
        .bind(&location_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test PostGIS locations");
    sqlx::query("DELETE FROM events WHERE aggregate_type = 'Shop' AND aggregate_id = ANY($1)")
        .bind(&aggregate_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test event streams");
    sqlx::query("DELETE FROM barber_profiles WHERE user_id = $1")
        .bind(owner_id)
        .execute(&mut *cleanup)
        .await
        .expect("delete test barber profile");
    sqlx::query("DELETE FROM user_credentials WHERE user_id = $1")
        .bind(owner_id)
        .execute(&mut *cleanup)
        .await
        .expect("delete test owner credential");
    cleanup.commit().await.expect("commit test cleanup");
}
