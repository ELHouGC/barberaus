use std::sync::Arc;

use deadpool_redis::{Config as RedisConfig, Runtime};
use serde_json::json;
use sqlx::{PgPool, postgres::PgPoolOptions};
use uuid::Uuid;

use crate::application::ports::account_deletion_repository::{
    AccountDeletionFinish, AccountDeletionStart,
};
use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        ports::{
            account_deletion_repository::AccountDeletionRepository,
            barber_profile_repository::BarberProfileRepository, shop_repository::ShopRepository,
        },
        services::account_deletion::AccountDeletionService,
        services::mobile_service_area_catalog::MobileServiceAreaCatalogService,
        shop_app::ShopApp,
    },
    cqrs::{create_barber_profile_cqrs, create_shop_cqrs},
    domain::{
        barber_profile::aggregate::barber_profile_id_for_user, shop::aggregate::NewShopBranch,
    },
    infrastructure::persistence::{
        pg_account_deletion_repository::PgAccountDeletionRepository,
        pg_barber_profile_repository::PgBarberProfileRepository,
        pg_geographic_area_repository::PgGeographicAreaRepository,
        pg_shop_repository::PgShopRepository,
    },
};

async fn connect_test_database() -> PgPool {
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
        .expect("apply all migrations");
    pool
}

async fn seed_account(pool: &PgPool, user_id: Uuid) {
    sqlx::query(
        r#"INSERT INTO user_credentials (user_id, email, password_hash, full_name, is_account_active)
           VALUES ($1, $2, 'test-only-password-hash', 'Account Deletion Test', TRUE)"#,
    )
    .bind(user_id)
    .bind(format!("account-deletion-{user_id}@example.test"))
    .execute(pool)
    .await
    .expect("seed account");
}

#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn account_deletion_anonymizes_client_data_and_retains_cleanup_history() {
    let pool = connect_test_database().await;
    let user_id = Uuid::new_v4();
    let asset_id = Uuid::new_v4();
    let notification_id = Uuid::new_v4();
    seed_account(&pool, user_id).await;

    let now = chrono::Utc::now();
    let avatar_url =
        format!("https://res.cloudinary.com/test/image/upload/v1/account-deletion/{asset_id}.jpg");

    sqlx::query("INSERT INTO account_views (view_id, payload) VALUES ($1, $2)")
        .bind(user_id.to_string())
        .bind(json!({
            "user_id": user_id,
            "identity": {
                "email": format!("account-deletion-{user_id}@example.test"),
                "full_name": "Account Deletion Test"
            },
            "client_profile": {
                "is_initialized": true,
                "selected_styles": ["skin_fade", "classic_cut"]
            }
        }))
        .execute(&pool)
        .await
        .expect("seed account view");

    sqlx::query(
        r#"INSERT INTO events
           (aggregate_type, aggregate_id, sequence, event_type, event_version, payload, metadata)
           VALUES ('userAccount', $1, 1, 'UserRegistered', '1.0', $2, '{}'::jsonb)"#,
    )
    .bind(user_id.to_string())
    .bind(json!({"UserRegistered": {
        "user_id": user_id,
        "email": format!("account-deletion-{user_id}@example.test"),
        "full_name": "Account Deletion Test",
        "date_of_birth": "1990-01-01",
        "gender": "PreferNotToSay",
        "registered_at": now
    }}))
    .execute(&pool)
    .await
    .expect("seed user event");

    sqlx::query(
        r#"INSERT INTO events
           (aggregate_type, aggregate_id, sequence, event_type, event_version, payload, metadata)
           VALUES ('userAccount', $1, 2, 'EmailVerified', '1.0', $2, '{}'::jsonb)"#,
    )
    .bind(user_id.to_string())
    .bind(json!({"EmailVerified": {
        "user_id": user_id,
        "verified_at": now
    }}))
    .execute(&pool)
    .await
    .expect("seed email verified event");

    sqlx::query(
        r#"INSERT INTO events
           (aggregate_type, aggregate_id, sequence, event_type, event_version, payload, metadata)
           VALUES ('ClientProfile', $1, 1, 'ClientProfileInitialized', '1.0', $2, '{}'::jsonb)"#,
    )
    .bind(user_id.to_string())
    .bind(json!({"ClientProfileInitialized": {
        "client_id": user_id,
        "created_at": now
    }}))
    .execute(&pool)
    .await
    .expect("seed client profile event");

    sqlx::query(
        r#"INSERT INTO avatar_assets
           (id, user_id, asset_url, crop_width, crop_height, status, is_selected)
           VALUES ($1, $2, $3, 100, 100, 'available', TRUE)"#,
    )
    .bind(asset_id)
    .bind(user_id)
    .bind(&avatar_url)
    .execute(&pool)
    .await
    .expect("seed saved avatar");

    sqlx::query(
        r#"INSERT INTO events
           (aggregate_type, aggregate_id, sequence, event_type, event_version, payload, metadata)
           VALUES ('ClientProfile', $1, 2, 'AvatarUpdated', '1.0', $2, '{}'::jsonb)"#,
    )
    .bind(user_id.to_string())
    .bind(json!({"AvatarUpdated": {
        "asset_id": asset_id,
        "avatar_url": avatar_url,
        "crop_coordinates": {"x": 0, "y": 0, "width": 100, "height": 100}
    }}))
    .execute(&pool)
    .await
    .expect("seed avatar event");

    sqlx::query(
        r#"INSERT INTO events
           (aggregate_type, aggregate_id, sequence, event_type, event_version, payload, metadata)
           VALUES ('ClientProfile', $1, 3, 'StylePreferencesUpdated', '1.0', $2, '{}'::jsonb)"#,
    )
    .bind(user_id.to_string())
    .bind(json!({"StylePreferencesUpdated": {
        "selected_styles": ["skin_fade", "classic_cut"],
        "updated_at": now
    }}))
    .execute(&pool)
    .await
    .expect("seed style event");

    sqlx::query(
        r#"INSERT INTO notifications
           (id, recipient_user_id, workspace_scope, notification_type, payload,
            source_aggregate_type, source_aggregate_id, source_event_sequence)
           VALUES ($1, $2, 'CLIENT', 'test_notification', '{}'::jsonb, 'ClientProfile', $2::text, 3)"#,
    )
    .bind(notification_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("seed notification");
    sqlx::query(
        "INSERT INTO notification_outbox (notification_id, delivery_channel) VALUES ($1, 'realtime')",
    )
    .bind(notification_id)
    .execute(&pool)
    .await
    .expect("seed notification outbox");

    sqlx::query(
        "INSERT INTO email_verifications (user_id, token_hash, expires_at) VALUES ($1, 'test-hash', NOW() + INTERVAL '1 hour')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("seed email verification");
    sqlx::query(
        "INSERT INTO verification_recovery_outbox (user_id, message_type, payload) VALUES ($1, 'complete_email_verification', '{}'::jsonb)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("seed verification recovery job");
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, token_hash, expires_at) VALUES ($1, $2, NOW() + INTERVAL '1 day')",
    )
    .bind(user_id)
    .bind(format!("legacy-test-hash-{user_id}"))
    .execute(&pool)
    .await
    .expect("seed legacy refresh token");
    sqlx::query(
        "INSERT INTO user_shop_memberships (user_id, tenant_id, role) VALUES ($1, 'legacy-tenant', 'BARBER')",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("seed legacy membership");

    let repository = PgAccountDeletionRepository::new(pool.clone());
    assert_eq!(
        repository.begin_deletion(user_id).await.unwrap(),
        AccountDeletionStart::Started
    );
    assert!(repository.is_deletion_blocked(user_id).await.unwrap());
    assert!(
        repository
            .list_pending_deletions(10)
            .await
            .unwrap()
            .contains(&user_id),
        "the pending-deletion worker query should include this account"
    );
    assert!(
        repository
            .list_current_shop_memberships(user_id)
            .await
            .unwrap()
            .is_empty()
    );

    assert_eq!(
        repository.finish_deletion(user_id).await.unwrap(),
        AccountDeletionFinish::Completed
    );

    let (email, full_name, active, deleted_at): (String, String, bool, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as(
            "SELECT email, full_name, is_account_active, deleted_at FROM user_credentials WHERE user_id = $1",
        )
        .bind(user_id)
        .fetch_one(&pool)
        .await
        .expect("read anonymized account");
    assert_eq!(email, format!("deleted+{user_id}@deleted.invalid"));
    assert_eq!(full_name, "Deleted account");
    assert!(!active);
    assert!(deleted_at.is_some());

    let avatar_state: (String, bool) =
        sqlx::query_as("SELECT status, is_selected FROM avatar_assets WHERE id = $1")
            .bind(asset_id)
            .fetch_one(&pool)
            .await
            .expect("read retained avatar cleanup state");
    assert_eq!(avatar_state, ("deletion_pending".to_string(), false));

    let cleanup_job: (Uuid, String, String) = sqlx::query_as(
        r#"SELECT user_id, asset_url, status
           FROM avatar_asset_cleanup_outbox WHERE asset_id = $1"#,
    )
    .bind(asset_id)
    .fetch_one(&pool)
    .await
    .expect("read durable avatar cleanup job");
    assert_eq!(cleanup_job.0, user_id);
    assert_eq!(cleanup_job.1, avatar_url);
    assert_eq!(cleanup_job.2, "pending");

    let (notification_count, outbox_count): (i64, i64) = sqlx::query_as(
        r#"SELECT
            (SELECT COUNT(*) FROM notifications WHERE recipient_user_id = $1),
            (SELECT COUNT(*) FROM notification_outbox AS outbox
             INNER JOIN notifications AS notification
               ON notification.id = outbox.notification_id
             WHERE notification.recipient_user_id = $1)"#,
    )
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .expect("check deleted inbox");
    assert_eq!((notification_count, outbox_count), (0, 0));

    let private_records: (i64, i64, i64, i64, i64) = sqlx::query_as(
        r#"SELECT
            (SELECT COUNT(*) FROM account_views WHERE view_id = $1),
            (SELECT COUNT(*) FROM email_verifications WHERE user_id = $2),
            (SELECT COUNT(*) FROM verification_recovery_outbox WHERE user_id = $2),
            (SELECT COUNT(*) FROM refresh_tokens WHERE user_id = $2),
            (SELECT COUNT(*) FROM user_shop_memberships WHERE user_id = $2)"#,
    )
    .bind(user_id.to_string())
    .bind(user_id)
    .fetch_one(&pool)
    .await
    .expect("check private account records");
    assert_eq!(private_records, (0, 0, 0, 0, 0));

    let registered_payload: serde_json::Value = sqlx::query_scalar(
        "SELECT payload FROM events WHERE aggregate_type = 'userAccount' AND aggregate_id = $1 AND event_type = 'UserRegistered'",
    )
    .bind(user_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read retained registration event");
    assert_eq!(
        registered_payload["UserRegistered"]["email"],
        format!("deleted+{user_id}@deleted.invalid")
    );
    assert_eq!(
        registered_payload["UserRegistered"]["full_name"],
        "Deleted account"
    );
    assert!(registered_payload["UserRegistered"]["date_of_birth"].is_null());
    assert!(registered_payload["UserRegistered"]["gender"].is_null());
    assert_eq!(
        registered_payload["UserRegistered"]["user_id"],
        Uuid::nil().to_string()
    );

    let verified_event_user_id: Uuid = sqlx::query_scalar(
        "SELECT (payload->'EmailVerified'->>'user_id')::UUID FROM events WHERE aggregate_type = 'userAccount' AND aggregate_id = $1 AND event_type = 'EmailVerified'",
    )
    .bind(user_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read retained redacted verification event");
    assert_eq!(verified_event_user_id, Uuid::nil());

    let avatar_event_url: String = sqlx::query_scalar(
        "SELECT payload->'AvatarUpdated'->>'avatar_url' FROM events WHERE aggregate_type = 'ClientProfile' AND aggregate_id = $1 AND event_type = 'AvatarUpdated'",
    )
    .bind(user_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read redacted avatar event");
    assert_eq!(avatar_event_url, "");

    let styles: Vec<String> = sqlx::query_scalar(
        "SELECT ARRAY(SELECT jsonb_array_elements_text(payload->'StylePreferencesUpdated'->'selected_styles')) FROM events WHERE aggregate_type = 'ClientProfile' AND aggregate_id = $1 AND event_type = 'StylePreferencesUpdated'",
    )
    .bind(user_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read redacted style event");
    assert!(styles.is_empty());

    assert!(
        !repository
            .list_pending_deletions(10)
            .await
            .unwrap()
            .contains(&user_id),
        "this account should no longer be pending after deletion completes"
    );
    assert_eq!(
        repository.finish_deletion(user_id).await.unwrap(),
        AccountDeletionFinish::AlreadyCompleted
    );
}

#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn account_deletion_anonymizes_barber_profile_without_losing_event_history() {
    let pool = connect_test_database().await;
    let user_id = Uuid::new_v4();
    let barber_id = Uuid::new_v4();
    seed_account(&pool, user_id).await;

    sqlx::query(
        r#"INSERT INTO barber_profiles
           (barber_id, user_id, display_name, specialties, is_listed)
           VALUES ($1, $2, 'Profile To Delete', ARRAY['haircutting'], TRUE)"#,
    )
    .bind(barber_id)
    .bind(user_id)
    .execute(&pool)
    .await
    .expect("seed barber profile");
    sqlx::query(
        r#"INSERT INTO barber_profile_audit_events
           (barber_id, event_sequence, event_type, actor_user_id, event_payload)
           VALUES ($1, 1, 'BarberProfileCreated', $2, $3)"#,
    )
    .bind(barber_id)
    .bind(user_id)
    .bind(json!({"owner_user_id": user_id, "display_name": "Profile To Delete"}))
    .execute(&pool)
    .await
    .expect("seed barber audit event");
    sqlx::query(
        r#"INSERT INTO events
           (aggregate_type, aggregate_id, sequence, event_type, event_version, payload, metadata)
           VALUES ('BarberProfile', $1, 1, 'BarberProfileCreated', '1.0', $2, '{}'::jsonb)"#,
    )
    .bind(barber_id.to_string())
    .bind(json!({"BarberProfileCreated": {
        "barber_id": barber_id,
        "owner_user_id": user_id,
        "display_name": "Profile To Delete",
        "specialties": ["haircutting"],
        "is_listed": true,
        "created_at": chrono::Utc::now()
    }}))
    .execute(&pool)
    .await
    .expect("seed barber event");

    let repository = PgAccountDeletionRepository::new(pool.clone());
    assert_eq!(
        repository.begin_deletion(user_id).await.unwrap(),
        AccountDeletionStart::Started
    );
    assert_eq!(
        repository.finish_deletion(user_id).await.unwrap(),
        AccountDeletionFinish::Completed
    );

    let (owner, display_name, specialties, is_listed): (
        Option<Uuid>, String, Vec<String>, bool
    ) = sqlx::query_as(
        "SELECT user_id, display_name, specialties, is_listed FROM barber_profiles WHERE barber_id = $1",
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("read retained neutral barber profile");
    assert_eq!(owner, None);
    assert_eq!(display_name, "Deleted account");
    assert!(specialties.is_empty());
    assert!(!is_listed);

    let (actor, payload): (Option<Uuid>, serde_json::Value) = sqlx::query_as(
        "SELECT actor_user_id, event_payload FROM barber_profile_audit_events WHERE barber_id = $1 AND event_sequence = 1",
    )
    .bind(barber_id)
    .fetch_one(&pool)
    .await
    .expect("read redacted barber audit");
    assert_eq!(actor, None);
    assert_eq!(payload["redacted"], true);

    let owner_event: Uuid = sqlx::query_scalar(
        "SELECT (payload->'BarberProfileCreated'->>'owner_user_id')::UUID FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = $1",
    )
    .bind(barber_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("read retained barber aggregate event");
    assert_eq!(owner_event, Uuid::nil());

    // Nullable ownership is deliberate. This legacy profile must not be
    // rediscovered as owned by an account after the tombstone is committed.
    let owner_repo = PgBarberProfileRepository::new(pool.clone());
    assert!(
        owner_repo
            .get_owner_user_id_for_barber(barber_id)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn account_deletion_refuses_shop_owners_until_ownership_is_transferred() {
    let pool = connect_test_database().await;
    let owner_id = Uuid::new_v4();
    let shop_id = Uuid::new_v4();
    let owner_membership_id = Uuid::new_v4();
    seed_account(&pool, owner_id).await;

    let mut tx = pool.begin().await.expect("begin owner shop seed");
    sqlx::query(
        r#"INSERT INTO shops (shop_id, owner_user_id, owner_membership_id, name)
           VALUES ($1, $2, $3, 'Account Deletion Owner Test Shop')"#,
    )
    .bind(shop_id)
    .bind(owner_id)
    .bind(owner_membership_id)
    .execute(&mut *tx)
    .await
    .expect("seed shop owner pointer");
    sqlx::query(
        r#"INSERT INTO shop_memberships
           (membership_id, shop_id, user_id, membership_origin, membership_status,
            member_role, created_by_user_id, created_at, decided_at)
           VALUES ($1, $2, $3, 'owner_created', 'active', 'owner', $3, NOW(), NOW())"#,
    )
    .bind(owner_membership_id)
    .bind(shop_id)
    .bind(owner_id)
    .execute(&mut *tx)
    .await
    .expect("seed owner membership");
    tx.commit().await.expect("commit owner shop seed");

    let repository = PgAccountDeletionRepository::new(pool.clone());
    assert_eq!(
        repository.begin_deletion(owner_id).await.unwrap(),
        AccountDeletionStart::OwnsShop
    );
    assert!(!repository.is_deletion_blocked(owner_id).await.unwrap());

    let deletion_requested_at: Option<chrono::DateTime<chrono::Utc>> =
        sqlx::query_scalar("SELECT deletion_requested_at FROM user_credentials WHERE user_id = $1")
            .bind(owner_id)
            .fetch_one(&pool)
            .await
            .expect("read owner deletion state");
    assert!(deletion_requested_at.is_none());
}

fn confirmed_branch(name: &str) -> NewShopBranch {
    NewShopBranch {
        branch_id: Uuid::new_v4(),
        location_id: Uuid::new_v4(),
        display_name: name.to_string(),
        address: Some(format!("{name}, Account Deletion E2E")),
        latitude: 36.7529,
        longitude: 3.0420,
        location_confirmed: true,
    }
}

async fn seed_barber_profile(pool: &PgPool, user_id: Uuid, display_name: &str) {
    seed_account(pool, user_id).await;
    let profile_repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let geographic_repository = Arc::new(PgGeographicAreaRepository::new(pool.clone()));
    let catalog = Arc::new(MobileServiceAreaCatalogService::new(
        None,
        geographic_repository,
    ));
    let app = BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        profile_repository,
        catalog,
    );
    app.create_profile(
        user_id,
        display_name.to_string(),
        vec!["haircutting".to_string()],
    )
    .await
    .expect("create barber profile");
}

#[tokio::test]
#[ignore = "requires dedicated PostgreSQL/PostGIS TEST_DATABASE_URL and isolated Redis TEST_REDIS_URL"]
async fn account_deletion_leaves_shop_notifies_owner_and_preserves_membership_history() {
    let pool = connect_test_database().await;
    let owner_id = Uuid::new_v4();
    let member_id = Uuid::new_v4();
    let late_invitee_id = Uuid::new_v4();
    let pending_applicant_id = Uuid::new_v4();
    seed_barber_profile(&pool, owner_id, "Deletion E2E Shop Owner").await;
    seed_barber_profile(&pool, member_id, "Deletion E2E Member").await;
    seed_barber_profile(&pool, late_invitee_id, "Deletion E2E Pending Invitee").await;
    seed_barber_profile(&pool, pending_applicant_id, "Deletion E2E Join Applicant").await;

    let profile_repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let catalog = Arc::new(MobileServiceAreaCatalogService::new(
        None,
        Arc::new(PgGeographicAreaRepository::new(pool.clone())),
    ));
    let barber_profile_app = Arc::new(BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        profile_repository,
        catalog,
    ));
    let shop_repository: Arc<dyn ShopRepository> = Arc::new(PgShopRepository::new(pool.clone()));
    let shop_app = Arc::new(ShopApp::new(
        create_shop_cqrs(pool.clone()),
        shop_repository,
        Arc::clone(&barber_profile_app),
    ));

    let created_shop = shop_app
        .create_shop(
            owner_id,
            Uuid::new_v4(),
            "Account Deletion E2E Shop".to_string(),
            Some("Verifies account departure from a real shop aggregate".to_string()),
            confirmed_branch("Central"),
        )
        .await
        .expect("create owner shop");
    let shop_id = created_shop.shop_id;
    let member_barber_id = barber_profile_id_for_user(member_id);
    let invitation = shop_app
        .invite_barber(owner_id, shop_id, member_barber_id)
        .await
        .expect("invite member");
    shop_app
        .decide_shop_invitation(member_id, shop_id, invitation.membership_id, true)
        .await
        .expect("member accepts invitation");
    let join_request = shop_app
        .request_to_join(pending_applicant_id, shop_id)
        .await
        .expect("separate account submits a pending join request");

    let redis_url = std::env::var("TEST_REDIS_URL")
        .expect("set TEST_REDIS_URL to an isolated disposable Redis instance");
    let redis_pool = RedisConfig::from_url(redis_url)
        .create_pool(Some(Runtime::Tokio1))
        .expect("create test Redis pool");
    let deletion_repository: Arc<dyn AccountDeletionRepository> =
        Arc::new(PgAccountDeletionRepository::new(pool.clone()));
    let deletion = AccountDeletionService::new(
        Arc::clone(&deletion_repository),
        Arc::clone(&shop_app),
        redis_pool,
    );

    // A pending deletion cannot acquire a new shop relationship. The event
    // trigger rejects the invitation before it can enter the Shop event stream.
    assert_eq!(
        deletion_repository
            .begin_deletion(late_invitee_id)
            .await
            .unwrap(),
        AccountDeletionStart::Started
    );
    let blocked_invitation = shop_app
        .invite_barber(
            owner_id,
            shop_id,
            barber_profile_id_for_user(late_invitee_id),
        )
        .await;
    assert!(blocked_invitation.is_err());
    let blocked_invitation_events: i64 = sqlx::query_scalar(
        r#"SELECT COUNT(*)::BIGINT
           FROM events
           WHERE aggregate_type = 'Shop'
             AND aggregate_id = $1
             AND event_type = 'ShopBarberInvited'
             AND payload->'ShopBarberInvited'->>'invited_user_id' = $2"#,
    )
    .bind(shop_id.to_string())
    .bind(late_invitee_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("check that a pending account was not invited");
    assert_eq!(blocked_invitation_events, 0);
    deletion
        .delete_account(late_invitee_id)
        .await
        .expect("background-safe retry completes a pending deletion");

    // Ownership remains a hard guard: a shop owner must transfer the shop first.
    let owner_error = deletion.delete_account(owner_id).await.unwrap_err();
    assert!(matches!(
        owner_error,
        crate::application::error::AppError::Conflict(
            crate::application::error::ConflictKind::AccountOwnsShop
        )
    ));
    assert!(!deletion.is_deletion_blocked(owner_id).await.unwrap());

    deletion
        .delete_account(member_id)
        .await
        .expect("delete the non-owner account and run shop departure workflow");
    assert!(deletion.is_deletion_blocked(member_id).await.unwrap());

    deletion
        .delete_account(pending_applicant_id)
        .await
        .expect("delete account with a pending join request and withdraw it");

    let (withdrawn_status, withdrawn_user_id): (String, Option<Uuid>) =
        sqlx::query_as(
            "SELECT membership_status, user_id FROM shop_memberships WHERE shop_id = $1 AND membership_id = $2",
        )
        .bind(shop_id)
        .bind(join_request.membership_id)
        .fetch_one(&pool)
        .await
        .expect("read retained withdrawn membership");
    assert_eq!(withdrawn_status, "withdrawn");
    assert_eq!(withdrawn_user_id, None);

    let withdrawal_notification: String = sqlx::query_scalar(
        r#"SELECT notification_type
           FROM notifications
           WHERE recipient_user_id = $1
             AND source_aggregate_type = 'Shop'
             AND source_aggregate_id = $2
             AND payload->>'membership_id' = $3
           ORDER BY created_at DESC
           LIMIT 1"#,
    )
    .bind(owner_id)
    .bind(shop_id.to_string())
    .bind(join_request.membership_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("shop owner receives withdrawn join request notification");
    assert_eq!(withdrawal_notification, "shop_join_request_withdrawn");

    let (membership_status, retained_user_id): (String, Option<Uuid>) =
        sqlx::query_as(
            "SELECT membership_status, user_id FROM shop_memberships WHERE shop_id = $1 AND membership_id = $2",
        )
        .bind(shop_id)
        .bind(invitation.membership_id)
        .fetch_one(&pool)
        .await
        .expect("read retained terminated membership");
    assert_eq!(membership_status, "terminated");
    assert_eq!(retained_user_id, None);

    let owner_notification: String = sqlx::query_scalar(
        r#"SELECT notification_type
           FROM notifications
           WHERE recipient_user_id = $1
             AND source_aggregate_type = 'Shop'
             AND source_aggregate_id = $2
             AND payload->>'membership_id' = $3
           ORDER BY created_at DESC
           LIMIT 1"#,
    )
    .bind(owner_id)
    .bind(shop_id.to_string())
    .bind(invitation.membership_id.to_string())
    .fetch_one(&pool)
    .await
    .expect("shop owner receives membership departure notification");
    assert_eq!(owner_notification, "shop_member_left");

    let pending_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::BIGINT FROM user_credentials WHERE user_id = $1 AND deletion_requested_at IS NOT NULL AND deleted_at IS NULL",
    )
    .bind(member_id)
    .fetch_one(&pool)
    .await
    .expect("check no pending deletion remains");
    assert_eq!(pending_count, 0);
}
