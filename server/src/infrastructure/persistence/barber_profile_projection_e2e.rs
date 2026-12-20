use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        ports::barber_profile_repository::BarberProfileRepository,
    },
    cqrs::create_barber_profile_cqrs,
    domain::{barber_profile::aggregate::barber_profile_id_for_user, errors::UserDomainError},
    infrastructure::persistence::pg_barber_profile_repository::PgBarberProfileRepository,
};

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
    let app = BarberProfileApp::new(create_barber_profile_cqrs(pool.clone()), repository);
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

    // Clean up this isolated E2E identity while retaining the production rule
    // that a profile cannot be detached from its owning account.
    let mut cleanup = pool.begin().await.expect("begin profile E2E cleanup");
    sqlx::query("DELETE FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1")
        .bind(barber_id.to_string())
        .execute(&mut *cleanup)
        .await
        .expect("delete profile event stream");
    sqlx::query("DELETE FROM barber_profile_audit_events WHERE barber_id = $1")
        .bind(barber_id)
        .execute(&mut *cleanup)
        .await
        .expect("delete profile audit timeline");
    sqlx::query("DELETE FROM barber_profiles WHERE barber_id = $1")
        .bind(barber_id)
        .execute(&mut *cleanup)
        .await
        .expect("delete profile projection");
    sqlx::query("DELETE FROM user_credentials WHERE user_id = $1")
        .bind(owner_user_id)
        .execute(&mut *cleanup)
        .await
        .expect("delete test account");
    cleanup.commit().await.expect("commit profile E2E cleanup");
}
