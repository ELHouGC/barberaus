use crate::{
    application::ports::notification::{
        NewNotification, NotificationOutbox, NotificationRepository,
    },
    domain::user::active_workspace::ActiveWorkspace,
    infrastructure::persistence::pg_notification_repository::PgNotificationRepository,
};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

async fn seed_account(pool: &PgPool, user_id: Uuid) {
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', 'Notification E2E Account')
        "#,
    )
    .bind(user_id)
    .bind(format!("notification-e2e-{user_id}@example.test"))
    .execute(pool)
    .await
    .expect("seed notification recipient");
}

fn notification(
    id: Uuid,
    recipient_user_id: Uuid,
    workspace_scope: ActiveWorkspace,
    source_aggregate_id: &str,
) -> NewNotification {
    NewNotification {
        id,
        recipient_user_id,
        workspace_scope,
        notification_type: "shop.join_request.submitted".to_string(),
        payload: json!({
            "version": 1,
            "shop_name": "Notification E2E Studio"
        }),
        source_aggregate_type: "Shop".to_string(),
        source_aggregate_id: source_aggregate_id.to_string(),
        source_event_sequence: 7,
    }
}

/// Proves inbox idempotency, account/workspace isolation, transactional outbox
/// creation, and lease-token protection using the real PostgreSQL schema.
///
/// Run against a dedicated PostgreSQL database after the normal migrations.
#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL database in TEST_DATABASE_URL"]
async fn notification_inbox_is_idempotent_workspace_scoped_and_outbox_leased() {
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

    let user_id = Uuid::new_v4();
    let other_user_id = Uuid::new_v4();
    seed_account(&pool, user_id).await;
    seed_account(&pool, other_user_id).await;

    // The caller controls the transaction. Rolling it back must remove both
    // the inbox item and its channel dispatch intents.
    let rollback_source_id = format!("notification-rollback-{}", Uuid::new_v4());
    let rollback_notification = notification(
        Uuid::new_v4(),
        user_id,
        ActiveWorkspace::Barber,
        &rollback_source_id,
    );
    let mut rollback_tx = pool.begin().await.expect("begin rollback transaction");
    let rollback_inserted =
        PgNotificationRepository::insert_in_transaction(&mut rollback_tx, &[rollback_notification])
            .await
            .expect("insert within rollback transaction");
    assert_eq!(rollback_inserted.len(), 1);
    rollback_tx
        .rollback()
        .await
        .expect("roll back inbox and outbox together");

    let rollback_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM notifications WHERE source_aggregate_id = $1",
    )
    .bind(&rollback_source_id)
    .fetch_one(&pool)
    .await
    .expect("check rolled-back notification");
    assert_eq!(rollback_count, 0);

    let source_aggregate_id = format!("notification-e2e-{}", Uuid::new_v4());
    let client_notification_id = Uuid::new_v4();
    let barber_notification_id = Uuid::new_v4();

    let client_notification = notification(
        client_notification_id,
        user_id,
        ActiveWorkspace::Client,
        &source_aggregate_id,
    );
    let barber_notification = notification(
        barber_notification_id,
        user_id,
        ActiveWorkspace::Barber,
        &source_aggregate_id,
    );

    let mut tx = pool.begin().await.expect("begin notification transaction");
    let inserted = PgNotificationRepository::insert_in_transaction(
        &mut tx,
        &[client_notification.clone(), barber_notification.clone()],
    )
    .await
    .expect("insert notifications and outbox records in one transaction");
    assert_eq!(inserted.len(), 2);
    tx.commit().await.expect("commit notification transaction");

    // A retry can use a new proposed row ID; event/recipient/workspace/type
    // uniqueness still prevents a second inbox item or second pair of jobs.
    let duplicate_client = notification(
        Uuid::new_v4(),
        user_id,
        ActiveWorkspace::Client,
        &source_aggregate_id,
    );
    let mut retry_tx = pool.begin().await.expect("begin replay transaction");
    let replayed =
        PgNotificationRepository::insert_in_transaction(&mut retry_tx, &[duplicate_client])
            .await
            .expect("idempotent source-event replay");
    assert!(replayed.is_empty());
    retry_tx.commit().await.expect("commit replay transaction");

    let repository = PgNotificationRepository::new(pool.clone());
    let client_items = repository
        .list_for_user(user_id, ActiveWorkspace::Client, None, 20)
        .await
        .expect("list client inbox");
    let barber_items = repository
        .list_for_user(user_id, ActiveWorkspace::Barber, None, 20)
        .await
        .expect("list barber inbox");

    assert_eq!(client_items.len(), 1);
    assert_eq!(client_items[0].id, client_notification_id);
    assert_eq!(barber_items.len(), 1);
    assert_eq!(barber_items[0].id, barber_notification_id);
    assert!(
        repository
            .list_for_user(other_user_id, ActiveWorkspace::Barber, None, 20)
            .await
            .expect("list another account inbox")
            .is_empty()
    );
    assert_eq!(
        repository
            .unread_count(user_id, ActiveWorkspace::Client)
            .await
            .expect("count client unread"),
        1
    );
    assert_eq!(
        repository
            .unread_count(user_id, ActiveWorkspace::Barber)
            .await
            .expect("count barber unread"),
        1
    );

    let outbox_count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::BIGINT
        FROM notification_outbox AS outbox
        JOIN notifications AS notification
          ON notification.id = outbox.notification_id
        WHERE notification.recipient_user_id = $1
          AND notification.source_aggregate_id = $2
        "#,
    )
    .bind(user_id)
    .bind(&source_aggregate_id)
    .fetch_one(&pool)
    .await
    .expect("count dispatch intents");
    assert_eq!(
        outbox_count, 4,
        "two channels for each workspace inbox item"
    );

    // A notification cannot be marked read through the other workspace or
    // by another account, even when its UUID is known.
    assert!(
        !repository
            .mark_read(user_id, ActiveWorkspace::Client, barber_notification_id)
            .await
            .expect("attempt cross-workspace read")
    );
    assert!(
        !repository
            .mark_read(
                other_user_id,
                ActiveWorkspace::Client,
                client_notification_id
            )
            .await
            .expect("attempt cross-account read")
    );
    assert!(
        repository
            .mark_read(user_id, ActiveWorkspace::Client, client_notification_id)
            .await
            .expect("mark client notification read")
    );
    assert!(
        repository
            .mark_read(user_id, ActiveWorkspace::Client, client_notification_id)
            .await
            .expect("repeat mark-read idempotently")
    );
    assert_eq!(
        repository
            .unread_count(user_id, ActiveWorkspace::Client)
            .await
            .expect("count client unread after read"),
        0
    );
    assert_eq!(
        repository
            .unread_count(user_id, ActiveWorkspace::Barber)
            .await
            .expect("barber unread remains independent"),
        1
    );

    // The ignored E2E uses a dedicated database that may be reused. Defer
    // pending/expired jobs from previous runs so the first claim below belongs
    // to this test's notifications, not leftover test data.
    sqlx::query(
        r#"
        UPDATE notification_outbox AS outbox
        SET
            available_at = CASE
                WHEN outbox.status = 'pending'
                    THEN CURRENT_TIMESTAMP + INTERVAL '1 hour'
                ELSE outbox.available_at
            END,
            locked_until = CASE
                WHEN outbox.status = 'processing'
                    THEN CURRENT_TIMESTAMP + INTERVAL '1 hour'
                ELSE outbox.locked_until
            END
        FROM notifications AS notification
        WHERE notification.id = outbox.notification_id
          AND notification.source_aggregate_id <> $1
          AND outbox.status IN ('pending', 'processing')
        "#,
    )
    .bind(&source_aggregate_id)
    .execute(&pool)
    .await
    .expect("isolate this run's outbox jobs");

    // Claim one due dispatch job, expire its lease, then reclaim it. The old
    // worker's token must no longer be able to acknowledge the job.
    let first_lease = Uuid::new_v4();
    let first_job = repository
        .claim_next(first_lease, 60)
        .await
        .expect("claim first outbox job")
        .expect("a due outbox job exists");

    // Several channel jobs are created for this test's two inbox items. Defer
    // the siblings so the expired lease is the only claimable row on retry.
    sqlx::query(
        r#"
        UPDATE notification_outbox
        SET available_at = CURRENT_TIMESTAMP + INTERVAL '1 hour'
        WHERE id <> $1 AND status = 'pending'
        "#,
    )
    .bind(first_job.id)
    .execute(&pool)
    .await
    .expect("defer sibling outbox jobs");

    sqlx::query(
        "UPDATE notification_outbox SET locked_until = CURRENT_TIMESTAMP - INTERVAL '1 second' WHERE id = $1",
    )
    .bind(first_job.id)
    .execute(&pool)
    .await
    .expect("expire first outbox lease");

    let second_lease = Uuid::new_v4();
    let reclaimed_job = repository
        .claim_next(second_lease, 60)
        .await
        .expect("reclaim expired outbox lease")
        .expect("expired job is claimable again");
    assert_eq!(reclaimed_job.id, first_job.id);
    assert_eq!(reclaimed_job.attempt_count, first_job.attempt_count + 1);

    assert!(
        !repository
            .mark_completed(first_job.id, first_lease)
            .await
            .expect("reject stale lease acknowledgement")
    );
    assert!(
        repository
            .mark_completed(reclaimed_job.id, second_lease)
            .await
            .expect("acknowledge current lease")
    );

    sqlx::query("DELETE FROM notifications WHERE source_aggregate_id = $1")
        .bind(&source_aggregate_id)
        .execute(&pool)
        .await
        .expect("clean up this run's inbox and outbox rows");

    pool.close().await;
}
