use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        error::{AppError, ConflictKind},
        ports::{
            barber_profile_repository::BarberProfileRepository, shop_repository::ShopRepository,
        },
        services::mobile_service_area_catalog::MobileServiceAreaCatalogService,
        shop_app::ShopApp,
    },
    cqrs::{create_barber_profile_cqrs, create_shop_cqrs},
    domain::{
        barber_profile::aggregate::barber_profile_id_for_user,
        shop::{aggregate::NewShopBranch, events::FormerOwnerRole},
    },
    infrastructure::persistence::{
        pg_barber_profile_repository::PgBarberProfileRepository,
        pg_geographic_area_repository::PgGeographicAreaRepository,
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

fn mobile_service_area_catalog(pool: &PgPool) -> Arc<MobileServiceAreaCatalogService> {
    Arc::new(MobileServiceAreaCatalogService::new(
        None,
        Arc::new(PgGeographicAreaRepository::new(pool.clone())),
    ))
}

fn branch(display_name: &str, latitude: f64, longitude: f64) -> NewShopBranch {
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

async fn seed_barber(pool: &PgPool, user_id: Uuid, display_name: &str) {
    seed_owner(pool, user_id).await;
    let repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let app = BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        repository,
        mobile_service_area_catalog(pool),
    );
    app.create_profile(
        user_id,
        display_name.to_string(),
        vec!["haircutting".to_string()],
    )
    .await
    .expect("seed test barber profile through BarberProfileAggregate");
}

async fn event_notification_recipients(
    pool: &PgPool,
    shop_id: Uuid,
    event_type: &str,
    membership_id: Uuid,
) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        r#"
        SELECT notification.recipient_user_id, notification.notification_type
        FROM notifications AS notification
        INNER JOIN shop_audit_events AS audit
            ON audit.shop_id = $2
           AND audit.event_sequence = notification.source_event_sequence
           AND audit.event_type = $3
           AND audit.event_payload ->> 'membership_id' = $4
        WHERE notification.source_aggregate_type = 'Shop'
          AND notification.source_aggregate_id = $1
        ORDER BY notification.recipient_user_id, notification.notification_type
        "#,
    )
    .bind(shop_id.to_string())
    .bind(shop_id)
    .bind(event_type)
    .bind(membership_id.to_string())
    .fetch_all(pool)
    .await
    .expect("read notifications produced by the selected shop event")
}

async fn event_notification_recipients_by_payload_id(
    pool: &PgPool,
    shop_id: Uuid,
    event_type: &str,
    payload_id_field: &str,
    payload_id: Uuid,
) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        r#"
        SELECT notification.recipient_user_id, notification.notification_type
        FROM notifications AS notification
        INNER JOIN shop_audit_events AS audit
            ON audit.shop_id = $2
           AND audit.event_sequence = notification.source_event_sequence
           AND audit.event_type = $3
           AND audit.event_payload ->> $4::text = $5::text
        WHERE notification.source_aggregate_type = 'Shop'
          AND notification.source_aggregate_id = $1
        ORDER BY notification.recipient_user_id, notification.notification_type
        "#,
    )
    .bind(shop_id.to_string())
    .bind(shop_id)
    .bind(event_type)
    .bind(payload_id_field)
    .bind(payload_id.to_string())
    .fetch_all(pool)
    .await
    .expect("read notifications produced by the selected Shop event")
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
    seed_barber(&pool, owner_id, "Projection E2E Barber").await;

    let cqrs = create_shop_cqrs(pool.clone());
    let shop_repository: Arc<dyn ShopRepository> = Arc::new(PgShopRepository::new(pool.clone()));
    let barber_profile_repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let barber_profile_app = Arc::new(BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        barber_profile_repository,
        mobile_service_area_catalog(&pool),
    ));
    let shop_app = ShopApp::new(Arc::clone(&cqrs), shop_repository, barber_profile_app);

    let shop_idempotency_key = Uuid::new_v4();
    let created_shop = shop_app
        .create_shop(
            owner_id,
            shop_idempotency_key,
            "Projection E2E Studio".to_string(),
            Some("Verifies the complete shop projection".to_string()),
            branch("Central", 36.7529, 3.0420),
        )
        .await
        .expect("create shop through ShopApp and verify its projection");
    let shop_id = created_shop.shop_id;
    let first_location_id = created_shop.location_id;

    let created_branch = shop_app
        .add_branch(
            owner_id,
            shop_id,
            "West End".to_string(),
            Some("West End, Algiers".to_string()),
            36.7118,
            3.1819,
            true,
        )
        .await
        .expect("add branch through ShopApp and verify its projection");
    let second_branch_id = created_branch.branch_id;
    let second_location_id = created_branch.location_id;

    shop_app
        .deactivate_branch(owner_id, shop_id, second_branch_id)
        .await
        .expect("deactivate branch through ShopApp and verify its projection");

    shop_app
        .reactivate_branch(owner_id, shop_id, second_branch_id)
        .await
        .expect("reactivate branch through ShopApp and verify its projection");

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
        sqlx::query_as("SELECT name, description, status FROM shops WHERE shop_id = $1")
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
        assert_eq!(
            pair[1].0,
            pair[0].0 + 1,
            "audit sequence must be contiguous"
        );
    }

    // Exercise publication, independent visibility preference, and
    // close/reopen status restoration through the real projection.
    let lifecycle_barber_user = Uuid::new_v4();
    seed_barber(&pool, lifecycle_barber_user, "Lifecycle Guard Barber").await;
    let lifecycle_barber_id: Uuid =
        sqlx::query_scalar("SELECT barber_id FROM barber_profiles WHERE user_id = $1")
            .bind(lifecycle_barber_user)
            .fetch_one(&pool)
            .await
            .expect("resolve lifecycle test barber identity");

    shop_app
        .set_public_visibility(owner_id, shop_id, false)
        .await
        .expect("owner can disable public visibility on a draft shop");
    shop_app
        .publish_shop(owner_id, shop_id)
        .await
        .expect("owner can publish a draft shop");

    let (published_status, published_visibility): (String, bool) =
        sqlx::query_as("SELECT status, public_visibility_enabled FROM shops WHERE shop_id = $1")
            .bind(shop_id)
            .fetch_one(&pool)
            .await
            .expect("read published shop state");
    assert_eq!(published_status, "published");
    assert!(!published_visibility, "published shops can remain private");

    shop_app
        .close_shop(owner_id, shop_id)
        .await
        .expect("owner can close a published shop");
    let (closed_status, closed_at): (String, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as("SELECT status, closed_at FROM shops WHERE shop_id = $1")
            .bind(shop_id)
            .fetch_one(&pool)
            .await
            .expect("read closed shop state");
    assert_eq!(closed_status, "closed");
    assert!(closed_at.is_some());

    let blocked_join_request = shop_app
        .request_to_join(lifecycle_barber_user, shop_id)
        .await;
    assert!(matches!(
        blocked_join_request,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::ShopClosed
        ))
    ));

    let blocked_shop_invitation = shop_app
        .invite_barber(owner_id, shop_id, lifecycle_barber_id)
        .await;
    assert!(matches!(
        blocked_shop_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::ShopClosed
        ))
    ));

    shop_app
        .set_public_visibility(owner_id, shop_id, true)
        .await
        .expect("owner can prepare visibility preference while closed");
    shop_app
        .reopen_shop(owner_id, shop_id)
        .await
        .expect("reopening restores the pre-closure published state");

    let (reopened_status, reopened_closed_at, reopened_visibility): (
        String,
        Option<chrono::DateTime<chrono::Utc>>,
        bool,
    ) = sqlx::query_as(
        "SELECT status, closed_at, public_visibility_enabled FROM shops WHERE shop_id = $1",
    )
    .bind(shop_id)
    .fetch_one(&pool)
    .await
    .expect("read reopened shop state");
    assert_eq!(reopened_status, "published");
    assert!(reopened_closed_at.is_none());
    assert!(reopened_visibility);

    let lifecycle_audit_types: Vec<String> = sqlx::query_scalar(
        "SELECT event_type FROM shop_audit_events WHERE shop_id = $1 ORDER BY event_sequence",
    )
    .bind(shop_id)
    .fetch_all(&pool)
    .await
    .expect("read publication and closure audit events");
    assert_eq!(
        lifecycle_audit_types,
        vec![
            "ShopCreated",
            "ShopBranchAdded",
            "ShopBranchDeactivated",
            "ShopBranchReactivated",
            "ShopPublicVisibilityChanged",
            "ShopPublished",
            "ShopClosed",
            "ShopPublicVisibilityChanged",
            "ShopReopened",
        ]
    );

    let owner_shop_summary = shop_app
        .list_for_user(owner_id)
        .await
        .expect("owner can read updated shop summary");
    assert_eq!(owner_shop_summary.len(), 1);
    assert_eq!(owner_shop_summary[0].status, "published");
    assert!(owner_shop_summary[0].public_visibility_enabled);

    // Verify the assignment lifecycle: explicit approval is required; a member
    // may cover multiple branches; deactivation cancels pending requests but
    // keeps active assignments dormant; membership termination ends all of them.
    let assignment_membership = shop_app
        .request_to_join(lifecycle_barber_user, shop_id)
        .await
        .expect("lifecycle test barber can request shop membership");
    shop_app
        .decide_join_request(owner_id, shop_id, assignment_membership.membership_id, true)
        .await
        .expect("owner can approve assignment test membership");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestSubmitted",
            assignment_membership.membership_id,
        )
        .await,
        vec![(owner_id, "shop_join_request_received".to_string())]
    );
    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestApproved",
            assignment_membership.membership_id,
        )
        .await,
        vec![(
            lifecycle_barber_user,
            "shop_join_request_approved".to_string()
        )]
    );

    let central_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, created_shop.branch_id)
        .await
        .expect("active barber can request assignment to a confirmed branch");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentRequested",
            "assignment_id",
            central_assignment.assignment_id,
        )
        .await,
        vec![(owner_id, "shop_branch_assignment_requested".to_string())]
    );
    shop_app
        .decide_branch_assignment(owner_id, shop_id, central_assignment.assignment_id, true)
        .await
        .expect("owner can approve the branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentApproved",
            "assignment_id",
            central_assignment.assignment_id,
        )
        .await,
        vec![(
            lifecycle_barber_user,
            "shop_branch_assignment_approved".to_string()
        )]
    );

    let duplicate_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, created_shop.branch_id)
        .await;
    assert!(matches!(
        duplicate_assignment,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::BranchAssignmentAlreadyCurrent
        ))
    ));

    let west_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, second_branch_id)
        .await
        .expect("same barber can request a second branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentRequested",
            "assignment_id",
            west_assignment.assignment_id,
        )
        .await,
        vec![(owner_id, "shop_branch_assignment_requested".to_string())]
    );
    shop_app
        .decide_branch_assignment(owner_id, shop_id, west_assignment.assignment_id, true)
        .await
        .expect("owner can approve a second branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentApproved",
            "assignment_id",
            west_assignment.assignment_id,
        )
        .await,
        vec![(
            lifecycle_barber_user,
            "shop_branch_assignment_approved".to_string()
        )]
    );
    shop_app
        .end_branch_assignment(
            lifecycle_barber_user,
            shop_id,
            west_assignment.assignment_id,
        )
        .await
        .expect("barber can voluntarily end an active branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentEnded",
            "assignment_id",
            west_assignment.assignment_id,
        )
        .await,
        vec![(owner_id, "shop_branch_assignment_ended".to_string())]
    );

    let pending_west_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, second_branch_id)
        .await
        .expect("terminal assignment history allows a fresh request");
    shop_app
        .deactivate_branch(owner_id, shop_id, second_branch_id)
        .await
        .expect("branch deactivation cancels its pending assignment requests");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchDeactivated",
            "branch_id",
            second_branch_id,
        )
        .await,
        vec![(
            lifecycle_barber_user,
            "shop_branch_assignment_cancelled".to_string()
        )]
    );

    let assignments_after_deactivation = shop_app
        .list_branch_assignments_for_manager(owner_id, shop_id)
        .await
        .expect("owner can inspect active and historical assignments");
    let assignment_status = |assignment_id| {
        assignments_after_deactivation
            .iter()
            .find(|assignment| assignment.assignment_id == assignment_id)
            .map(|assignment| assignment.assignment_status.as_str())
    };
    assert_eq!(
        assignment_status(central_assignment.assignment_id),
        Some("active"),
        "deactivating another branch does not terminate this active assignment"
    );
    assert_eq!(
        assignment_status(west_assignment.assignment_id),
        Some("ended")
    );
    assert_eq!(
        assignment_status(pending_west_assignment.assignment_id),
        Some("cancelled")
    );

    let inactive_branch_request = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, second_branch_id)
        .await;
    assert!(matches!(
        inactive_branch_request,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::BranchNotActive
        ))
    ));
    shop_app
        .reactivate_branch(owner_id, shop_id, second_branch_id)
        .await
        .expect("branch can be reactivated after the pending request was cancelled");

    let rejected_west_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, second_branch_id)
        .await
        .expect("barber can make a fresh request after branch reactivation");
    shop_app
        .decide_branch_assignment(owner_id, shop_id, rejected_west_assignment.assignment_id, false)
        .await
        .expect("owner can reject a branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentRejected",
            "assignment_id",
            rejected_west_assignment.assignment_id,
        )
        .await,
        vec![(
            lifecycle_barber_user,
            "shop_branch_assignment_rejected".to_string()
        )]
    );

    let withdrawn_west_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, second_branch_id)
        .await
        .expect("barber can request another assignment after rejection");
    shop_app
        .withdraw_branch_assignment(
            lifecycle_barber_user,
            shop_id,
            withdrawn_west_assignment.assignment_id,
        )
        .await
        .expect("barber can withdraw a pending branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentWithdrawn",
            "assignment_id",
            withdrawn_west_assignment.assignment_id,
        )
        .await,
        vec![(owner_id, "shop_branch_assignment_withdrawn".to_string())]
    );

    let removed_west_assignment = shop_app
        .request_branch_assignment(lifecycle_barber_user, shop_id, second_branch_id)
        .await
        .expect("barber can request assignment after withdrawing the previous request");
    shop_app
        .decide_branch_assignment(owner_id, shop_id, removed_west_assignment.assignment_id, true)
        .await
        .expect("owner can approve the replacement branch assignment");
    shop_app
        .end_branch_assignment(owner_id, shop_id, removed_west_assignment.assignment_id)
        .await
        .expect("owner can remove an active branch assignment");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopBranchAssignmentEnded",
            "assignment_id",
            removed_west_assignment.assignment_id,
        )
        .await,
        vec![(
            lifecycle_barber_user,
            "shop_branch_assignment_removed".to_string()
        )]
    );

    shop_app
        .terminate_membership(owner_id, shop_id, assignment_membership.membership_id)
        .await
        .expect("membership termination ends the member's current branch assignments");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopMembershipTerminated",
            assignment_membership.membership_id,
        )
        .await,
        vec![(lifecycle_barber_user, "shop_membership_removed".to_string())]
    );
    let assignments_after_termination = shop_app
        .list_branch_assignments_for_manager(owner_id, shop_id)
        .await
        .expect("owner can inspect assignment history after membership termination");
    let status_after_termination = |assignment_id| {
        assignments_after_termination
            .iter()
            .find(|assignment| assignment.assignment_id == assignment_id)
            .map(|assignment| assignment.assignment_status.as_str())
    };
    assert_eq!(
        status_after_termination(central_assignment.assignment_id),
        Some("ended")
    );
    assert_eq!(
        status_after_termination(pending_west_assignment.assignment_id),
        Some("cancelled")
    );

    let member_assignment_history = shop_app
        .list_my_branch_assignments(lifecycle_barber_user, shop_id)
        .await
        .expect("member can still read their retained assignment history");
    assert_eq!(member_assignment_history.len(), 6);

    // Exercise the new retained membership-request lifecycle through
    // ShopApp and the real PostgreSQL event projection.
    let applicant_one = Uuid::new_v4();
    let applicant_two = Uuid::new_v4();
    let applicant_three = Uuid::new_v4();
    let applicant_six = Uuid::new_v4();
    let applicant_seven = Uuid::new_v4();
    let non_barber_user = Uuid::new_v4();
    seed_barber(&pool, applicant_one, "Join Request Applicant One").await;
    seed_barber(&pool, applicant_two, "Join Request Applicant Two").await;
    seed_barber(&pool, applicant_three, "Join Request Applicant Three").await;
    seed_barber(&pool, applicant_six, "Ownership Transfer Exit Applicant").await;
    seed_barber(
        &pool,
        applicant_seven,
        "Ownership Transfer Termination Applicant",
    )
    .await;
    seed_owner(&pool, non_barber_user).await;

    let non_barber_request = shop_app.request_to_join(non_barber_user, shop_id).await;
    assert!(matches!(
        non_barber_request,
        Err(AppError::User(
            crate::domain::errors::UserDomainError::NotABarber
        ))
    ));

    let approved_request = shop_app
        .request_to_join(applicant_one, shop_id)
        .await
        .expect("barber can submit a join request");
    assert_eq!(approved_request.status, "pending_approval");

    let pending_requests = shop_app
        .list_pending_join_requests(owner_id, shop_id)
        .await
        .expect("shop owner can list pending join requests");
    assert_eq!(pending_requests.len(), 1);
    assert_eq!(
        pending_requests[0].membership_id,
        approved_request.membership_id
    );
    assert_eq!(
        pending_requests[0].display_name,
        "Join Request Applicant One"
    );

    let outsider_requests = shop_app
        .list_pending_join_requests(applicant_two, shop_id)
        .await
        .expect("non-owner cannot read pending join-request details");
    assert!(outsider_requests.is_empty());

    let repeated_pending_request = shop_app.request_to_join(applicant_one, shop_id).await;
    assert!(matches!(
        repeated_pending_request,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::MembershipAlreadyPending
        ))
    ));

    shop_app
        .decide_join_request(owner_id, shop_id, approved_request.membership_id, true)
        .await
        .expect("shop owner can approve a pending join request");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestSubmitted",
            approved_request.membership_id,
        )
        .await,
        vec![(owner_id, "shop_join_request_received".to_string())]
    );
    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestApproved",
            approved_request.membership_id,
        )
        .await,
        vec![(applicant_one, "shop_join_request_approved".to_string())]
    );

    let rejected_request = shop_app
        .request_to_join(applicant_two, shop_id)
        .await
        .expect("another barber can submit a join request");
    shop_app
        .decide_join_request(owner_id, shop_id, rejected_request.membership_id, false)
        .await
        .expect("shop owner can reject a pending join request");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestRejected",
            rejected_request.membership_id,
        )
        .await,
        vec![(applicant_two, "shop_join_request_rejected".to_string())]
    );

    let withdrawn_request = shop_app
        .request_to_join(applicant_three, shop_id)
        .await
        .expect("a third barber can submit a join request");
    shop_app
        .withdraw_join_request(applicant_three, shop_id, withdrawn_request.membership_id)
        .await
        .expect("applicant can withdraw their own pending request");

    assert!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestWithdrawn",
            withdrawn_request.membership_id,
        )
        .await
        .is_empty(),
        "an applicant withdrawing their own request should not receive a redundant notification"
    );

    let membership_states: Vec<(Uuid, String)> = sqlx::query_as(
        r#"
        SELECT membership_id, membership_status
        FROM shop_memberships
        WHERE shop_id = $1
          AND membership_id = ANY($2)
        ORDER BY membership_id
        "#,
    )
    .bind(shop_id)
    .bind(vec![
        approved_request.membership_id,
        rejected_request.membership_id,
        withdrawn_request.membership_id,
    ])
    .fetch_all(&pool)
    .await
    .expect("read projected join-request lifecycle states");

    let states_by_id = membership_states
        .into_iter()
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(
        states_by_id
            .get(&approved_request.membership_id)
            .map(String::as_str),
        Some("active")
    );
    assert_eq!(
        states_by_id
            .get(&rejected_request.membership_id)
            .map(String::as_str),
        Some("rejected")
    );
    assert_eq!(
        states_by_id
            .get(&withdrawn_request.membership_id)
            .map(String::as_str),
        Some("withdrawn")
    );

    let pending_after_decisions = shop_app
        .list_pending_join_requests(owner_id, shop_id)
        .await
        .expect("pending request list reflects decisions");
    assert!(pending_after_decisions.is_empty());

    let applicant_two_barber_id: Uuid =
        sqlx::query_scalar("SELECT barber_id FROM barber_profiles WHERE user_id = $1")
            .bind(applicant_two)
            .fetch_one(&pool)
            .await
            .expect("resolve second applicant's public barber ID");
    let applicant_three_barber_id: Uuid =
        sqlx::query_scalar("SELECT barber_id FROM barber_profiles WHERE user_id = $1")
            .bind(applicant_three)
            .fetch_one(&pool)
            .await
            .expect("resolve third applicant's public barber ID");

    let missing_barber_invitation = shop_app
        .invite_barber(owner_id, shop_id, Uuid::new_v4())
        .await;
    assert!(matches!(
        missing_barber_invitation,
        Err(AppError::NotFound(
            crate::application::error::Resource::BarberProfile
        ))
    ));

    let unauthorized_invitation = shop_app
        .invite_barber(applicant_one, shop_id, applicant_two_barber_id)
        .await;
    assert!(matches!(
        unauthorized_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::Forbidden
        ))
    ));

    let accepted_invitation = shop_app
        .invite_barber(owner_id, shop_id, applicant_two_barber_id)
        .await
        .expect("shop owner can invite an account-owned barber profile");
    assert_eq!(accepted_invitation.status, "pending_acceptance");
    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopBarberInvited",
            accepted_invitation.membership_id,
        )
        .await,
        vec![(applicant_two, "shop_invitation_received".to_string())]
    );

    let invited_account_inbox = shop_app
        .list_pending_invitations(applicant_two)
        .await
        .expect("invited barber can list pending invitations addressed to their account");
    assert_eq!(invited_account_inbox.len(), 1);
    assert_eq!(invited_account_inbox[0].shop_id, shop_id);
    assert_eq!(invited_account_inbox[0].shop_name, "Projection E2E Studio");
    assert_eq!(
        invited_account_inbox[0].membership_id,
        accepted_invitation.membership_id
    );

    let other_account_inbox = shop_app
        .list_pending_invitations(applicant_one)
        .await
        .expect("invitation inbox is scoped to the authenticated account");
    assert!(other_account_inbox.is_empty());

    let duplicate_invitation = shop_app
        .invite_barber(owner_id, shop_id, applicant_two_barber_id)
        .await;
    assert!(matches!(
        duplicate_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::MembershipAlreadyPending
        ))
    ));

    let request_against_pending_invitation = shop_app.request_to_join(applicant_two, shop_id).await;
    assert!(matches!(
        request_against_pending_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::MembershipAlreadyPending
        ))
    ));

    let wrong_invitee_acceptance = shop_app
        .decide_shop_invitation(
            applicant_one,
            shop_id,
            accepted_invitation.membership_id,
            true,
        )
        .await;
    assert!(matches!(
        wrong_invitee_acceptance,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::Forbidden
        ))
    ));

    shop_app
        .decide_shop_invitation(
            applicant_two,
            shop_id,
            accepted_invitation.membership_id,
            true,
        )
        .await
        .expect("invited barber can accept the invitation");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopInvitationAccepted",
            accepted_invitation.membership_id,
        )
        .await,
        vec![(owner_id, "shop_invitation_accepted".to_string())]
    );

    assert!(
        shop_app
            .list_pending_invitations(applicant_two)
            .await
            .expect("accepted invitation no longer appears in pending inbox")
            .is_empty()
    );

    let duplicate_active_invitation = shop_app
        .invite_barber(owner_id, shop_id, applicant_two_barber_id)
        .await;
    assert!(matches!(
        duplicate_active_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::MembershipAlreadyActive
        ))
    ));

    let declined_invitation = shop_app
        .invite_barber(owner_id, shop_id, applicant_three_barber_id)
        .await
        .expect("shop owner can invite a second barber");
    shop_app
        .decide_shop_invitation(
            applicant_three,
            shop_id,
            declined_invitation.membership_id,
            false,
        )
        .await
        .expect("invited barber can decline the invitation");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopInvitationDeclined",
            declined_invitation.membership_id,
        )
        .await,
        vec![(owner_id, "shop_invitation_declined".to_string())]
    );

    let repeated_invitation_response = shop_app
        .decide_shop_invitation(
            applicant_three,
            shop_id,
            declined_invitation.membership_id,
            true,
        )
        .await;
    assert!(matches!(
        repeated_invitation_response,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::MembershipInvitationNotPending
        ))
    ));

    let reinvitation = shop_app
        .invite_barber(owner_id, shop_id, applicant_three_barber_id)
        .await
        .expect("a declined invitation can be followed by a new invitation");
    assert_ne!(
        reinvitation.membership_id,
        declined_invitation.membership_id
    );
    shop_app
        .decide_shop_invitation(applicant_three, shop_id, reinvitation.membership_id, true)
        .await
        .expect("barber can accept a new invitation after declining the old one");

    let invitation_rows: Vec<(Uuid, String, String, Option<Uuid>, bool, bool)> = sqlx::query_as(
        r#"
            SELECT
                membership_id,
                membership_origin,
                membership_status,
                created_by_user_id,
                decided_at IS NOT NULL,
                ended_at IS NOT NULL
            FROM shop_memberships
            WHERE shop_id = $1
              AND membership_id = ANY($2)
            ORDER BY membership_id
            "#,
    )
    .bind(shop_id)
    .bind(vec![
        accepted_invitation.membership_id,
        declined_invitation.membership_id,
        reinvitation.membership_id,
    ])
    .fetch_all(&pool)
    .await
    .expect("read persisted invitation lifecycle states");

    let invitations_by_id = invitation_rows
        .into_iter()
        .map(|row| (row.0, (row.1, row.2, row.3, row.4, row.5)))
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(
        invitations_by_id.get(&accepted_invitation.membership_id),
        Some(&(
            "shop_invitation".to_string(),
            "active".to_string(),
            Some(owner_id),
            true,
            false,
        ))
    );
    assert_eq!(
        invitations_by_id.get(&declined_invitation.membership_id),
        Some(&(
            "shop_invitation".to_string(),
            "rejected".to_string(),
            Some(owner_id),
            true,
            true,
        ))
    );
    assert_eq!(
        invitations_by_id.get(&reinvitation.membership_id),
        Some(&(
            "shop_invitation".to_string(),
            "active".to_string(),
            Some(owner_id),
            true,
            false,
        ))
    );

    let invitation_audit_events: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT event_type
        FROM shop_audit_events
        WHERE shop_id = $1
          AND event_type IN (
              'ShopBarberInvited',
              'ShopInvitationAccepted',
              'ShopInvitationDeclined'
          )
        ORDER BY event_sequence
        "#,
    )
    .bind(shop_id)
    .fetch_all(&pool)
    .await
    .expect("read invitation audit events");
    assert_eq!(
        invitation_audit_events,
        vec![
            "ShopBarberInvited",
            "ShopInvitationAccepted",
            "ShopBarberInvited",
            "ShopInvitationDeclined",
            "ShopBarberInvited",
            "ShopInvitationAccepted",
        ]
    );

    // Exercise the manager permission lifecycle and current-state authorization.
    let applicant_four = Uuid::new_v4();
    let applicant_five = Uuid::new_v4();
    seed_barber(&pool, applicant_four, "Manager Review Applicant").await;
    seed_barber(&pool, applicant_five, "Post Revocation Applicant").await;

    let missing_manager_barber = shop_app
        .invite_manager(owner_id, shop_id, Uuid::new_v4())
        .await;
    assert!(matches!(
        missing_manager_barber,
        Err(AppError::NotFound(
            crate::application::error::Resource::BarberProfile
        ))
    ));

    let manager_invitation = shop_app
        .invite_manager(owner_id, shop_id, applicant_two_barber_id)
        .await
        .expect("owner can invite an existing active barber member as manager");
    assert_eq!(manager_invitation.status, "pending_acceptance");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerInvited",
            "manager_grant_id",
            manager_invitation.manager_grant_id,
        )
        .await,
        vec![(
            applicant_two,
            "shop_manager_invitation_received".to_string()
        )]
    );

    let manager_inbox = shop_app
        .list_pending_manager_invitations(applicant_two)
        .await
        .expect("manager invitee can list their pending manager invitations");
    assert_eq!(manager_inbox.len(), 1);
    assert_eq!(manager_inbox[0].shop_id, shop_id);
    assert_eq!(
        manager_inbox[0].manager_grant_id,
        manager_invitation.manager_grant_id
    );

    assert!(
        shop_app
            .list_pending_manager_invitations(applicant_three)
            .await
            .expect("manager inbox is account-scoped")
            .is_empty()
    );

    let wrong_manager_acceptance = shop_app
        .decide_manager_invitation(
            applicant_three,
            shop_id,
            manager_invitation.manager_grant_id,
            true,
        )
        .await;
    assert!(matches!(
        wrong_manager_acceptance,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::Forbidden
        ))
    ));

    shop_app
        .decide_manager_invitation(
            applicant_two,
            shop_id,
            manager_invitation.manager_grant_id,
            true,
        )
        .await
        .expect("the invited active member can accept manager permission");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerInvitationAccepted",
            "manager_grant_id",
            manager_invitation.manager_grant_id,
        )
        .await,
        vec![(
            owner_id,
            "shop_manager_invitation_accepted".to_string()
        )]
    );

    assert!(
        shop_app
            .list_pending_manager_invitations(applicant_two)
            .await
            .expect("accepted manager invitation leaves the pending inbox")
            .is_empty()
    );

    let owner_manager_list = shop_app
        .list_manager_grants(owner_id, shop_id)
        .await
        .expect("owner can list current manager grants");
    assert_eq!(owner_manager_list.len(), 1);
    assert_eq!(
        owner_manager_list[0].manager_grant_id,
        manager_invitation.manager_grant_id
    );
    assert_eq!(owner_manager_list[0].user_id, applicant_two);
    assert_eq!(owner_manager_list[0].status, "active");

    assert!(
        shop_app
            .list_manager_grants(applicant_two, shop_id)
            .await
            .expect("manager-grant administration list is owner-scoped")
            .is_empty()
    );

    let member_summary = shop_app
        .list_for_user(applicant_two)
        .await
        .expect("manager remains an ordinary barber member");
    assert_eq!(member_summary.len(), 1);
    assert_eq!(member_summary[0].membership_role, "barber");
    assert!(member_summary[0].is_manager);

    let owner_roster = shop_app
        .list_active_members(owner_id, shop_id)
        .await
        .expect("owner can list the active shop roster");
    assert_eq!(owner_roster.len(), 4);
    assert_eq!(owner_roster[0].member_role, "owner");
    assert_eq!(owner_roster[0].user_id, owner_id);
    let roster_manager = owner_roster
        .iter()
        .find(|member| member.user_id == applicant_two)
        .expect("roster includes active manager");
    assert!(roster_manager.is_manager);
    assert_eq!(
        roster_manager.membership_id,
        accepted_invitation.membership_id
    );

    let manager_roster = shop_app
        .list_active_members(applicant_two, shop_id)
        .await
        .expect("active manager can list the active shop roster");
    assert_eq!(manager_roster.len(), 4);
    assert!(
        manager_roster
            .iter()
            .any(|member| member.user_id == owner_id)
    );

    let ordinary_member_roster = shop_app
        .list_active_members(applicant_one, shop_id)
        .await
        .expect("ordinary barber cannot read management roster");
    assert!(ordinary_member_roster.is_empty());

    let manager_cannot_appoint_another_manager = shop_app
        .invite_manager(applicant_two, shop_id, applicant_three_barber_id)
        .await;
    assert!(matches!(
        manager_cannot_appoint_another_manager,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::Forbidden
        ))
    ));

    let applicant_four_barber_id: Uuid =
        sqlx::query_scalar("SELECT barber_id FROM barber_profiles WHERE user_id = $1")
            .bind(applicant_four)
            .fetch_one(&pool)
            .await
            .expect("resolve manager-review applicant barber ID");
    let non_member_manager_invitation = shop_app
        .invite_manager(owner_id, shop_id, applicant_four_barber_id)
        .await;
    assert!(matches!(
        non_member_manager_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::ManagerMembershipNotEligible
        ))
    ));
    let manager_cannot_issue_barber_invitation = shop_app
        .invite_barber(applicant_two, shop_id, applicant_four_barber_id)
        .await;
    assert!(matches!(
        manager_cannot_issue_barber_invitation,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::Forbidden
        ))
    ));

    let manager_review_request = shop_app
        .request_to_join(applicant_four, shop_id)
        .await
        .expect("another barber can submit a request while a manager grant is active");
    let mut expected_manager_review_recipients = vec![
        (owner_id, "shop_join_request_received".to_string()),
        (applicant_two, "shop_join_request_received".to_string()),
    ];
    expected_manager_review_recipients.sort_by_key(|(user_id, _)| *user_id);
    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestSubmitted",
            manager_review_request.membership_id,
        )
        .await,
        expected_manager_review_recipients
    );
    let manager_pending_requests = shop_app
        .list_pending_join_requests(applicant_two, shop_id)
        .await
        .expect("active manager can see pending join requests");
    assert_eq!(manager_pending_requests.len(), 1);
    assert_eq!(
        manager_pending_requests[0].membership_id,
        manager_review_request.membership_id
    );
    shop_app
        .decide_join_request(
            applicant_two,
            shop_id,
            manager_review_request.membership_id,
            true,
        )
        .await
        .expect("active manager can approve a pending barber request");

    let manager_rejection_request = shop_app
        .request_to_join(applicant_five, shop_id)
        .await
        .expect("another barber can submit a join request for manager rejection");
    let mut expected_manager_rejection_recipients = vec![
        (owner_id, "shop_join_request_received".to_string()),
        (applicant_two, "shop_join_request_received".to_string()),
    ];
    expected_manager_rejection_recipients.sort_by_key(|(user_id, _)| *user_id);
    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopJoinRequestSubmitted",
            manager_rejection_request.membership_id,
        )
        .await,
        expected_manager_rejection_recipients
    );
    shop_app
        .decide_join_request(
            applicant_two,
            shop_id,
            manager_rejection_request.membership_id,
            false,
        )
        .await
        .expect("active manager can reject a pending barber request");

    let rejected_by_manager: String = sqlx::query_scalar(
        "SELECT membership_status FROM shop_memberships WHERE shop_id = $1 AND membership_id = $2",
    )
    .bind(shop_id)
    .bind(manager_rejection_request.membership_id)
    .fetch_one(&pool)
    .await
    .expect("read manager-rejected request");
    assert_eq!(rejected_by_manager, "rejected");

    shop_app
        .revoke_manager_grant(owner_id, shop_id, manager_invitation.manager_grant_id)
        .await
        .expect("owner can revoke an accepted manager grant");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerGrantRevoked",
            "manager_grant_id",
            manager_invitation.manager_grant_id,
        )
        .await,
        vec![(applicant_two, "shop_manager_grant_revoked".to_string())]
    );

    let revoked_manager_action_after_revoke = shop_app
        .request_to_join(applicant_five, shop_id)
        .await
        .expect("a new barber can submit a request after manager revocation");
    let manager_cannot_list_after_revoke = shop_app
        .list_pending_join_requests(applicant_two, shop_id)
        .await
        .expect("revoked manager no longer sees pending requests");
    assert!(manager_cannot_list_after_revoke.is_empty());

    let manager_cannot_approve_after_revoke = shop_app
        .decide_join_request(
            applicant_two,
            shop_id,
            revoked_manager_action_after_revoke.membership_id,
            true,
        )
        .await;
    assert!(matches!(
        manager_cannot_approve_after_revoke,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::Forbidden
        ))
    ));

    let member_after_revoke = sqlx::query_as::<_, (String, String)>(
        r#"
        SELECT membership.membership_status, grant_row.grant_status
        FROM shop_memberships AS membership
        INNER JOIN shop_manager_grants AS grant_row
            ON grant_row.shop_id = membership.shop_id
           AND grant_row.membership_id = membership.membership_id
        WHERE membership.shop_id = $1
          AND grant_row.manager_grant_id = $2
        "#,
    )
    .bind(shop_id)
    .bind(manager_invitation.manager_grant_id)
    .fetch_one(&pool)
    .await
    .expect("read membership and revoked manager grant");
    assert_eq!(
        member_after_revoke,
        ("active".to_string(), "revoked".to_string())
    );
    let member_summary_after_revoke = shop_app
        .list_for_user(applicant_two)
        .await
        .expect("manager membership remains visible after revocation");
    assert_eq!(member_summary_after_revoke.len(), 1);
    assert!(!member_summary_after_revoke[0].is_manager);

    let declined_manager_invitation = shop_app
        .invite_manager(owner_id, shop_id, applicant_three_barber_id)
        .await
        .expect("owner can invite a different active member as manager");
    shop_app
        .decide_manager_invitation(
            applicant_three,
            shop_id,
            declined_manager_invitation.manager_grant_id,
            false,
        )
        .await
        .expect("invited member can decline manager permission");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerInvitationDeclined",
            "manager_grant_id",
            declined_manager_invitation.manager_grant_id,
        )
        .await,
        vec![(
            owner_id,
            "shop_manager_invitation_declined".to_string()
        )]
    );

    let cancelled_manager_invitation = shop_app
        .invite_manager(owner_id, shop_id, applicant_three_barber_id)
        .await
        .expect("owner can re-invite after a declined manager invitation");
    shop_app
        .cancel_manager_invitation(
            owner_id,
            shop_id,
            cancelled_manager_invitation.manager_grant_id,
        )
        .await
        .expect("owner can cancel a pending manager invitation");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerInvitationCancelled",
            "manager_grant_id",
            cancelled_manager_invitation.manager_grant_id,
        )
        .await,
        vec![(
            applicant_three,
            "shop_manager_invitation_cancelled".to_string()
        )]
    );

    let manager_grant_rows: Vec<(Uuid, String, bool, bool)> = sqlx::query_as(
        r#"
        SELECT
            manager_grant_id,
            grant_status,
            decided_at IS NOT NULL,
            ended_at IS NOT NULL
        FROM shop_manager_grants
        WHERE shop_id = $1
          AND manager_grant_id = ANY($2)
        ORDER BY manager_grant_id
        "#,
    )
    .bind(shop_id)
    .bind(vec![
        manager_invitation.manager_grant_id,
        declined_manager_invitation.manager_grant_id,
        cancelled_manager_invitation.manager_grant_id,
    ])
    .fetch_all(&pool)
    .await
    .expect("read retained manager grant lifecycle rows");
    let grants_by_id = manager_grant_rows
        .into_iter()
        .map(|row| (row.0, (row.1, row.2, row.3)))
        .collect::<std::collections::HashMap<_, _>>();
    assert_eq!(
        grants_by_id.get(&manager_invitation.manager_grant_id),
        Some(&("revoked".to_string(), true, true))
    );
    assert_eq!(
        grants_by_id.get(&declined_manager_invitation.manager_grant_id),
        Some(&("declined".to_string(), true, true))
    );
    assert_eq!(
        grants_by_id.get(&cancelled_manager_invitation.manager_grant_id),
        Some(&("cancelled".to_string(), true, true))
    );

    let manager_audit_events: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT event_type
        FROM shop_audit_events
        WHERE shop_id = $1
          AND event_type LIKE 'ShopManager%'
        ORDER BY event_sequence
        "#,
    )
    .bind(shop_id)
    .fetch_all(&pool)
    .await
    .expect("read manager lifecycle audit events");
    assert_eq!(
        manager_audit_events,
        vec![
            "ShopManagerInvited",
            "ShopManagerInvitationAccepted",
            "ShopManagerGrantRevoked",
            "ShopManagerInvited",
            "ShopManagerInvitationDeclined",
            "ShopManagerInvited",
            "ShopManagerInvitationCancelled",
        ]
    );

    // Membership termination and voluntary leave retain membership history
    // and end manager permission in the same projected shop event.
    let reappointed_manager = shop_app
        .invite_manager(owner_id, shop_id, applicant_two_barber_id)
        .await
        .expect("owner can reappoint a manager after an earlier grant was revoked");
    shop_app
        .decide_manager_invitation(
            applicant_two,
            shop_id,
            reappointed_manager.manager_grant_id,
            true,
        )
        .await
        .expect("reappointed manager can accept");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerInvitationAccepted",
            "manager_grant_id",
            reappointed_manager.manager_grant_id,
        )
        .await,
        vec![(
            owner_id,
            "shop_manager_invitation_accepted".to_string()
        )]
    );
    let second_manager = shop_app
        .invite_manager(owner_id, shop_id, applicant_three_barber_id)
        .await
        .expect("owner can appoint another existing active member");
    shop_app
        .decide_manager_invitation(
            applicant_three,
            shop_id,
            second_manager.manager_grant_id,
            true,
        )
        .await
        .expect("second manager can accept");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopManagerInvitationAccepted",
            "manager_grant_id",
            second_manager.manager_grant_id,
        )
        .await,
        vec![(
            owner_id,
            "shop_manager_invitation_accepted".to_string()
        )]
    );

    let manager_cannot_terminate_another_manager = shop_app
        .terminate_membership(applicant_three, shop_id, accepted_invitation.membership_id)
        .await;
    assert!(matches!(
        manager_cannot_terminate_another_manager,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::CannotTerminateManager
        ))
    ));

    shop_app
        .terminate_membership(owner_id, shop_id, accepted_invitation.membership_id)
        .await
        .expect("owner can terminate a manager membership");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopMembershipTerminated",
            accepted_invitation.membership_id,
        )
        .await,
        vec![(applicant_two, "shop_membership_removed".to_string())]
    );

    let terminated_manager_projection: (String, String, bool) = sqlx::query_as(
        r#"
        SELECT membership.membership_status, grant_row.grant_status,
               membership.ended_at IS NOT NULL AND grant_row.ended_at IS NOT NULL
        FROM shop_memberships AS membership
        INNER JOIN shop_manager_grants AS grant_row
            ON grant_row.shop_id = membership.shop_id
           AND grant_row.membership_id = membership.membership_id
        WHERE membership.shop_id = $1
          AND membership.membership_id = $2
          AND grant_row.manager_grant_id = $3
        "#,
    )
    .bind(shop_id)
    .bind(accepted_invitation.membership_id)
    .bind(reappointed_manager.manager_grant_id)
    .fetch_one(&pool)
    .await
    .expect("read atomic manager-membership termination projection");
    assert_eq!(
        terminated_manager_projection,
        ("terminated".to_string(), "revoked".to_string(), true)
    );
    assert!(
        shop_app
            .list_for_user(applicant_two)
            .await
            .expect("terminated member is no longer included in active shop list")
            .is_empty()
    );

    let pending_grant_for_terminated_barber = shop_app
        .invite_manager(owner_id, shop_id, applicant_four_barber_id)
        .await
        .expect("owner can issue a pending manager invitation to an active barber");
    shop_app
        .terminate_membership(
            applicant_three,
            shop_id,
            manager_review_request.membership_id,
        )
        .await
        .expect("active manager can terminate an ordinary barber membership");
    let terminated_barber: (String, String, bool) = sqlx::query_as(
        r#"
        SELECT membership.membership_status, grant_row.grant_status,
               membership.ended_at IS NOT NULL AND grant_row.ended_at IS NOT NULL
        FROM shop_memberships AS membership
        INNER JOIN shop_manager_grants AS grant_row
            ON grant_row.shop_id = membership.shop_id
           AND grant_row.membership_id = membership.membership_id
        WHERE membership.shop_id = $1
          AND membership.membership_id = $2
          AND grant_row.manager_grant_id = $3
        "#,
    )
    .bind(shop_id)
    .bind(manager_review_request.membership_id)
    .bind(pending_grant_for_terminated_barber.manager_grant_id)
    .fetch_one(&pool)
    .await
    .expect("read terminated barber and cancelled pending manager grant");
    assert_eq!(
        terminated_barber,
        ("terminated".to_string(), "cancelled".to_string(), true)
    );

    shop_app
        .leave_shop(applicant_three, shop_id)
        .await
        .expect("manager can voluntarily leave the shop");

    assert_eq!(
        event_notification_recipients(
            &pool,
            shop_id,
            "ShopMembershipTerminated",
            reinvitation.membership_id,
        )
        .await,
        vec![(owner_id, "shop_member_left".to_string())]
    );

    let manager_leave_projection: (String, String, bool) = sqlx::query_as(
        r#"
        SELECT membership.membership_status, grant_row.grant_status,
               membership.ended_at IS NOT NULL AND grant_row.ended_at IS NOT NULL
        FROM shop_memberships AS membership
        INNER JOIN shop_manager_grants AS grant_row
            ON grant_row.shop_id = membership.shop_id
           AND grant_row.membership_id = membership.membership_id
        WHERE membership.shop_id = $1
          AND membership.membership_id = $2
          AND grant_row.manager_grant_id = $3
        "#,
    )
    .bind(shop_id)
    .bind(reinvitation.membership_id)
    .bind(second_manager.manager_grant_id)
    .fetch_one(&pool)
    .await
    .expect("read manager voluntary-leave projection");
    assert_eq!(
        manager_leave_projection,
        ("terminated".to_string(), "revoked".to_string(), true)
    );

    shop_app
        .decide_join_request(
            owner_id,
            shop_id,
            revoked_manager_action_after_revoke.membership_id,
            true,
        )
        .await
        .expect("shop owner can approve the remaining pending barber request");
    shop_app
        .leave_shop(applicant_five, shop_id)
        .await
        .expect("ordinary barber can voluntarily leave the shop");
    let voluntary_leave_status: (String, bool) = sqlx::query_as(
        r#"
        SELECT membership_status, ended_at IS NOT NULL
        FROM shop_memberships
        WHERE shop_id = $1
          AND membership_id = $2
        "#,
    )
    .bind(shop_id)
    .bind(revoked_manager_action_after_revoke.membership_id)
    .fetch_one(&pool)
    .await
    .expect("read voluntary-leave projection");
    assert_eq!(voluntary_leave_status, ("terminated".to_string(), true));

    let owner_leave = shop_app.leave_shop(owner_id, shop_id).await;
    assert!(matches!(
        owner_leave,
        Err(AppError::Shop(
            crate::domain::errors::ShopDomainError::OwnerMustTransferBeforeLeaving
        ))
    ));

    // A proposed owner who leaves must not strand a pending transfer or block
    // the current owner from proposing a transfer to another active member.
    let exit_membership = shop_app
        .request_to_join(applicant_six, shop_id)
        .await
        .expect("additional barber can request to join");
    shop_app
        .decide_join_request(owner_id, shop_id, exit_membership.membership_id, true)
        .await
        .expect("owner can approve the additional barber");
    let cancelled_transfer = shop_app
        .propose_ownership_transfer(
            owner_id,
            shop_id,
            exit_membership.membership_id,
            FormerOwnerRole::Barber,
        )
        .await
        .expect("owner can propose transfer to the additional member");
    shop_app
        .leave_shop(applicant_six, shop_id)
        .await
        .expect("proposed owner can leave before accepting");
    let cancelled_transfer_status: String = sqlx::query_scalar(
        "SELECT transfer_status FROM shop_ownership_transfers WHERE shop_id=$1 AND transfer_id=$2",
    )
    .bind(shop_id)
    .bind(cancelled_transfer)
    .fetch_one(&pool)
    .await
    .expect("read transfer cancelled by membership exit");
    assert_eq!(cancelled_transfer_status, "cancelled");
    assert!(
        shop_app
            .list_pending_ownership_transfers(applicant_six)
            .await
            .expect("cancelled transfer is removed from the recipient inbox")
            .is_empty()
    );
    // The owner-driven termination path must cancel the same pending
    // transfer lifecycle, not just the voluntary-leave path above.
    let termination_membership = shop_app
        .request_to_join(applicant_seven, shop_id)
        .await
        .expect("another barber can request to join");
    shop_app
        .decide_join_request(
            owner_id,
            shop_id,
            termination_membership.membership_id,
            true,
        )
        .await
        .expect("owner can approve the second additional barber");
    let cancelled_by_termination = shop_app
        .propose_ownership_transfer(
            owner_id,
            shop_id,
            termination_membership.membership_id,
            FormerOwnerRole::Barber,
        )
        .await
        .expect("owner can propose transfer to the second additional barber");
    shop_app
        .terminate_membership(owner_id, shop_id, termination_membership.membership_id)
        .await
        .expect("owner can terminate the proposed owner before acceptance");
    let terminated_target_transfer_status: String = sqlx::query_scalar(
        "SELECT transfer_status FROM shop_ownership_transfers WHERE shop_id=$1 AND transfer_id=$2",
    )
    .bind(shop_id)
    .bind(cancelled_by_termination)
    .fetch_one(&pool)
    .await
    .expect("read transfer cancelled by owner termination");
    assert_eq!(terminated_target_transfer_status, "cancelled");
    assert!(
        shop_app
            .list_pending_ownership_transfers(applicant_seven)
            .await
            .expect("terminated proposed owner no longer sees the transfer")
            .is_empty()
    );

    let transfer_after_member_exit = shop_app
        .propose_ownership_transfer(
            owner_id,
            shop_id,
            approved_request.membership_id,
            FormerOwnerRole::Barber,
        )
        .await
        .expect("cancelled transfer no longer blocks a fresh proposal");
    shop_app
        .withdraw_ownership_transfer(owner_id, shop_id, transfer_after_member_exit)
        .await
        .expect("owner can withdraw the fresh proposal");

    let applicant_one_barber_id: Uuid =
        sqlx::query_scalar("SELECT barber_id FROM barber_profiles WHERE user_id=$1")
            .bind(applicant_one)
            .fetch_one(&pool)
            .await
            .expect("resolve proposed owner's barber profile");
    let pending_grant_for_promoted_owner = shop_app
        .invite_manager(owner_id, shop_id, applicant_one_barber_id)
        .await
        .expect("owner can invite the proposed owner to manager permission before transfer");

    let withdrawn_transfer = shop_app
        .propose_ownership_transfer(
            owner_id,
            shop_id,
            approved_request.membership_id,
            FormerOwnerRole::Barber,
        )
        .await
        .expect("owner can propose an ownership transfer");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopOwnershipTransferProposed",
            "transfer_id",
            withdrawn_transfer,
        )
        .await,
        vec![(
            applicant_one,
            "shop_ownership_transfer_proposed".to_string()
        )]
    );
    shop_app
        .withdraw_ownership_transfer(owner_id, shop_id, withdrawn_transfer)
        .await
        .expect("current owner can withdraw a pending transfer");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopOwnershipTransferWithdrawn",
            "transfer_id",
            withdrawn_transfer,
        )
        .await,
        vec![(
            applicant_one,
            "shop_ownership_transfer_withdrawn".to_string()
        )]
    );
    let withdrawn_status: String = sqlx::query_scalar(
        "SELECT transfer_status FROM shop_ownership_transfers WHERE shop_id=$1 AND transfer_id=$2",
    )
    .bind(shop_id)
    .bind(withdrawn_transfer)
    .fetch_one(&pool)
    .await
    .expect("read withdrawn ownership transfer");
    assert_eq!(withdrawn_status, "withdrawn");

    let first_transfer = shop_app
        .propose_ownership_transfer(
            owner_id,
            shop_id,
            approved_request.membership_id,
            FormerOwnerRole::Barber,
        )
        .await
        .expect("owner can propose transfer to an active barber member");
    let transfer_inbox = shop_app
        .list_pending_ownership_transfers(applicant_one)
        .await
        .expect("proposed owner can see their transfer invitation");
    assert_eq!(transfer_inbox.len(), 1);
    assert_eq!(transfer_inbox[0].transfer_id, first_transfer);
    shop_app
        .decide_ownership_transfer(applicant_one, shop_id, first_transfer, false)
        .await
        .expect("proposed owner can reject transfer");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopOwnershipTransferRejected",
            "transfer_id",
            first_transfer,
        )
        .await,
        vec![(
            owner_id,
            "shop_ownership_transfer_rejected".to_string()
        )]
    );
    let rejected_transfer_status: String = sqlx::query_scalar(
        "SELECT transfer_status FROM shop_ownership_transfers WHERE shop_id=$1 AND transfer_id=$2",
    )
    .bind(shop_id)
    .bind(first_transfer)
    .fetch_one(&pool)
    .await
    .expect("read rejected ownership transfer");
    assert_eq!(rejected_transfer_status, "rejected");

    let accepted_transfer = shop_app
        .propose_ownership_transfer(
            owner_id,
            shop_id,
            approved_request.membership_id,
            FormerOwnerRole::Manager,
        )
        .await
        .expect("owner can create a fresh transfer after rejection");
    shop_app
        .decide_ownership_transfer(applicant_one, shop_id, accepted_transfer, true)
        .await
        .expect("proposed owner can accept transfer");
    assert_eq!(
        event_notification_recipients_by_payload_id(
            &pool,
            shop_id,
            "ShopOwnershipTransferAccepted",
            "transfer_id",
            accepted_transfer,
        )
        .await,
        vec![(
            owner_id,
            "shop_ownership_transfer_accepted".to_string()
        )]
    );
    let owner_projection: (Uuid, String, String) = sqlx::query_as(
        r#"SELECT shop.owner_user_id, former.member_role, transfer.transfer_status
           FROM shops AS shop
           JOIN shop_memberships AS former ON former.shop_id=shop.shop_id AND former.user_id=$2
           JOIN shop_ownership_transfers AS transfer ON transfer.shop_id=shop.shop_id AND transfer.transfer_id=$3
           WHERE shop.shop_id=$1"#
    ).bind(shop_id).bind(owner_id).bind(accepted_transfer).fetch_one(&pool).await
        .expect("read accepted ownership transfer projection");
    assert_eq!(
        owner_projection,
        (applicant_one, "barber".to_string(), "accepted".to_string())
    );
    let promoted_owner_pending_grant: String = sqlx::query_scalar(
        "SELECT grant_status FROM shop_manager_grants WHERE shop_id=$1 AND manager_grant_id=$2",
    )
    .bind(shop_id)
    .bind(pending_grant_for_promoted_owner.manager_grant_id)
    .fetch_one(&pool)
    .await
    .expect("read manager invitation cancelled by ownership transfer");
    assert_eq!(promoted_owner_pending_grant, "cancelled");
    let former_owner_manager: String = sqlx::query_scalar(
        "SELECT grant_status FROM shop_manager_grants WHERE shop_id=$1 AND membership_id=(SELECT membership_id FROM shop_memberships WHERE shop_id=$1 AND user_id=$2)"
    ).bind(shop_id).bind(owner_id).fetch_one(&pool).await
        .expect("former owner receives selected manager grant");
    assert_eq!(former_owner_manager, "active");
    let new_owner_roster = shop_app
        .list_active_members(applicant_one, shop_id)
        .await
        .expect("new owner can manage member roster");
    assert!(
        new_owner_roster
            .iter()
            .any(|member| member.user_id == owner_id && member.is_manager)
    );

    let termination_audit: Vec<serde_json::Value> = sqlx::query_scalar(
        r#"
        SELECT event_payload
        FROM shop_audit_events
        WHERE shop_id = $1 AND event_type = 'ShopMembershipTerminated'
        ORDER BY event_sequence
        "#,
    )
    .bind(shop_id)
    .fetch_all(&pool)
    .await
    .expect("read membership termination audit history");
    // The assignment-member exit, four earlier lifecycle actions and the
    // two transfer-target exit cases each produce one retained audit record.
    assert_eq!(termination_audit.len(), 7);
    assert_eq!(termination_audit[0]["kind"], "removed_by_shop");
    assert_eq!(termination_audit[1]["kind"], "removed_by_shop");
    assert_eq!(termination_audit[2]["kind"], "removed_by_shop");
    assert_eq!(termination_audit[3]["kind"], "voluntary_leave");
    assert_eq!(termination_audit[4]["kind"], "voluntary_leave");
    assert_eq!(termination_audit[5]["kind"], "voluntary_leave");
    assert_eq!(termination_audit[6]["kind"], "removed_by_shop");
    assert_eq!(
        termination_audit[5]["cancelled_ownership_transfer_ids"][0],
        serde_json::json!(cancelled_transfer)
    );
    assert_eq!(
        termination_audit[6]["cancelled_ownership_transfer_ids"][0],
        serde_json::json!(cancelled_by_termination)
    );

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
        recovered.location_id, failed_location_id,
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
    let aggregate_ids = shop_ids.iter().map(ToString::to_string).collect::<Vec<_>>();
    let location_ids = vec![first_location_id, second_location_id, failed_location_id];
    let mut cleanup = pool.begin().await.expect("begin test cleanup transaction");
    // Historical manager grants and ownership proposals retain RESTRICT
    // references to memberships, so remove dependent test rows first.
    sqlx::query("DELETE FROM shop_ownership_transfers WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test ownership-transfer rows");
    sqlx::query("DELETE FROM shop_manager_grants WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test manager-grant rows");
    sqlx::query("DELETE FROM shop_audit_events WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test audit rows");
    sqlx::query("DELETE FROM shop_branch_assignments WHERE shop_id = ANY($1)")
        .bind(&shop_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test branch assignment rows");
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
        .expect("delete test shop event streams");
    let test_user_ids = vec![
        owner_id,
        lifecycle_barber_user,
        applicant_one,
        applicant_two,
        applicant_three,
        applicant_four,
        applicant_five,
        applicant_six,
        applicant_seven,
        non_barber_user,
    ];
    let barber_ids = test_user_ids
        .iter()
        .copied()
        .map(barber_profile_id_for_user)
        .collect::<Vec<_>>();
    let barber_aggregate_ids = barber_ids
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>();
    sqlx::query(
        "DELETE FROM events WHERE aggregate_type = 'BarberProfile' AND aggregate_id = ANY($1)",
    )
    .bind(&barber_aggregate_ids)
    .execute(&mut *cleanup)
    .await
    .expect("delete test barber-profile event streams");
    sqlx::query("DELETE FROM barber_profile_audit_events WHERE barber_id = ANY($1)")
        .bind(&barber_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test barber-profile audit rows");
    sqlx::query("DELETE FROM barber_profiles WHERE user_id = ANY($1)")
        .bind(&test_user_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test barber profiles");
    sqlx::query("DELETE FROM user_credentials WHERE user_id = ANY($1)")
        .bind(&test_user_ids)
        .execute(&mut *cleanup)
        .await
        .expect("delete test user credentials");
    cleanup.commit().await.expect("commit test cleanup");
}
