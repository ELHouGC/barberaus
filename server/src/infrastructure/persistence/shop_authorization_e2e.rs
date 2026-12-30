use crate::{
    application::{
        barber_profile_app::BarberProfileApp,
        error::AppError,
        ports::{
            barber_profile_repository::BarberProfileRepository,
            shop_repository::ShopRepository,
        },
        services::mobile_service_area_catalog::MobileServiceAreaCatalogService,
        shop_app::ShopApp,
    },
    cqrs::{create_barber_profile_cqrs, create_shop_cqrs},
    domain::{
        barber_profile::aggregate::barber_profile_id_for_user,
        errors::ShopDomainError,
        shop::aggregate::NewShopBranch,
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

async fn seed_barber(pool: &PgPool, user_id: Uuid, display_name: &str) {
    sqlx::query(
        r#"
        INSERT INTO user_credentials (user_id, email, password_hash, full_name)
        VALUES ($1, $2, 'test-only-password-hash', $3)
        "#,
    )
    .bind(user_id)
    .bind(format!("shop-auth-{user_id}@example.test"))
    .bind(display_name)
    .execute(pool)
    .await
    .expect("seed test account");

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
    .expect("seed barber profile through BarberProfileAggregate");
}

fn shop_app(pool: &PgPool) -> ShopApp {
    let barber_profile_repository: Arc<dyn BarberProfileRepository> =
        Arc::new(PgBarberProfileRepository::new(pool.clone()));
    let barber_profile_app = Arc::new(BarberProfileApp::new(
        create_barber_profile_cqrs(pool.clone()),
        barber_profile_repository,
        mobile_service_area_catalog(pool),
    ));
    let shop_repository: Arc<dyn ShopRepository> =
        Arc::new(PgShopRepository::new(pool.clone()));

    ShopApp::new(
        create_shop_cqrs(pool.clone()),
        shop_repository,
        barber_profile_app,
    )
}

/// Exercises shop authorization against the real PostgreSQL event store and
/// relational read models. A manager in one shop is also an ordinary member
/// in another, proving that authority does not follow the account across
/// tenant boundaries and that foreign resource IDs cannot mutate another
/// shop's aggregate.
#[tokio::test]
#[ignore = "requires a dedicated PostgreSQL/PostGIS database in TEST_DATABASE_URL"]
async fn shop_authorization_is_scoped_to_each_membership_and_aggregate() {
    let database_url = std::env::var("TEST_DATABASE_URL")
        .expect("set TEST_DATABASE_URL to a dedicated PostgreSQL/PostGIS test database");
    let pool = PgPoolOptions::new()
        .max_connections(8)
        .connect(&database_url)
        .await
        .expect("connect to TEST_DATABASE_URL");

    sqlx::migrate!()
        .run(&pool)
        .await
        .expect("apply the complete migration sequence");

    let owner_a = Uuid::new_v4();
    let owner_b = Uuid::new_v4();
    let manager_user = Uuid::new_v4();
    let manager_b_user = Uuid::new_v4();
    let applicant_a = Uuid::new_v4();
    let applicant_b = Uuid::new_v4();
    let applicant_after_revocation = Uuid::new_v4();

    for (user_id, name) in [
        (owner_a, "Tenant A Owner"),
        (owner_b, "Tenant B Owner"),
        (manager_user, "Multi-shop Barber"),
        (manager_b_user, "Tenant B Manager"),
        (applicant_a, "Tenant A Applicant"),
        (applicant_b, "Tenant B Applicant"),
        (applicant_after_revocation, "Post-revocation Applicant"),
    ] {
        seed_barber(&pool, user_id, name).await;
    }

    let shops = shop_app(&pool);
    let shop_a = shops
        .create_shop(
            owner_a,
            Uuid::new_v4(),
            "Tenant A Studio".to_string(),
            None,
            branch("A Main", 36.7529, 3.0420),
        )
        .await
        .expect("create tenant A shop");
    let shop_b = shops
        .create_shop(
            owner_b,
            Uuid::new_v4(),
            "Tenant B Studio".to_string(),
            None,
            branch("B Main", 36.7118, 3.1819),
        )
        .await
        .expect("create tenant B shop");

    // The same account is an active manager in A and an ordinary barber
    // member in B. Membership and authority must remain tenant-specific.
    let manager_membership_a = shops
        .request_to_join(manager_user, shop_a.shop_id)
        .await
        .expect("request membership in tenant A");
    shops
        .decide_join_request(owner_a, shop_a.shop_id, manager_membership_a.membership_id, true)
        .await
        .expect("tenant A owner approves membership");

    let manager_invitation = shops
        .invite_manager(
            owner_a,
            shop_a.shop_id,
            barber_profile_id_for_user(manager_user),
        )
        .await
        .expect("tenant A owner invites manager");
    shops
        .decide_manager_invitation(
            manager_user,
            shop_a.shop_id,
            manager_invitation.manager_grant_id,
            true,
        )
        .await
        .expect("invitee accepts tenant A manager grant");

    let manager_membership_b = shops
        .request_to_join(manager_user, shop_b.shop_id)
        .await
        .expect("request membership in tenant B");
    shops
        .decide_join_request(owner_b, shop_b.shop_id, manager_membership_b.membership_id, true)
        .await
        .expect("tenant B owner approves ordinary membership");

    let manager_b_membership = shops
        .request_to_join(manager_b_user, shop_b.shop_id)
        .await
        .expect("tenant B manager requests membership");
    shops
        .decide_join_request(owner_b, shop_b.shop_id, manager_b_membership.membership_id, true)
        .await
        .expect("tenant B owner approves its own manager");

    let manager_b_invitation = shops
        .invite_manager(
            owner_b,
            shop_b.shop_id,
            barber_profile_id_for_user(manager_b_user),
        )
        .await
        .expect("tenant B owner invites a tenant B manager");

    let pending_a = shops
        .request_to_join(applicant_a, shop_a.shop_id)
        .await
        .expect("create tenant A pending join request");
    let pending_b = shops
        .request_to_join(applicant_b, shop_b.shop_id)
        .await
        .expect("create tenant B pending join request");
    let pending_a_after_revocation = shops
        .request_to_join(applicant_after_revocation, shop_a.shop_id)
        .await
        .expect("create second tenant A pending join request");

    // A's branch manager may operate in A but must not acquire manager
    // visibility or authority over B, even though the account is a member of B.
    let manager_shops = shops
        .list_for_user(manager_user)
        .await
        .expect("list the manager's active shop memberships");
    let tenant_a_summary = manager_shops
        .iter()
        .find(|shop| shop.shop_id == shop_a.shop_id)
        .expect("tenant A membership is present");
    let tenant_b_summary = manager_shops
        .iter()
        .find(|shop| shop.shop_id == shop_b.shop_id)
        .expect("tenant B membership is present");
    assert!(tenant_a_summary.is_manager);
    assert!(!tenant_b_summary.is_manager);

    assert!(
        shops
            .list_pending_join_requests(manager_user, shop_b.shop_id)
            .await
            .expect("tenant B pending requests are filtered for this actor")
            .is_empty(),
        "manager authority from tenant A must not expose tenant B requests"
    );
    assert!(
        shops
            .list_active_members(manager_user, shop_b.shop_id)
            .await
            .expect("tenant B roster query is actor-scoped")
            .is_empty(),
        "ordinary membership in tenant B must not grant manager roster access"
    );
    assert!(
        shops
            .list_branch_assignments_for_manager(manager_user, shop_b.shop_id)
            .await
            .expect("tenant B assignment query is actor-scoped")
            .is_empty(),
        "manager authority from tenant A must not expose tenant B assignments"
    );
    assert_eq!(
        shops
            .list_manager_grants(owner_b, shop_b.shop_id)
            .await
            .expect("tenant B owner can list its manager grants")
            .len(),
        1,
        "tenant B must contain a manager grant for the cross-tenant read test"
    );
    assert!(
        shops
            .list_manager_grants(owner_a, shop_b.shop_id)
            .await
            .expect("tenant B manager-grant query is owner-scoped")
            .is_empty(),
        "ownership of tenant A must not expose tenant B manager grants"
    );
    assert!(
        shops
            .list_active_members(owner_a, shop_b.shop_id)
            .await
            .expect("tenant B roster query is owner-scoped")
            .is_empty(),
        "ownership of tenant A must not expose tenant B's roster"
    );

    assert!(matches!(
        shops
            .decide_join_request(manager_user, shop_b.shop_id, pending_b.membership_id, true)
            .await,
        Err(AppError::Shop(ShopDomainError::Forbidden))
    ), "manager authority from tenant A must not approve tenant B requests");

    // Resource identifiers are scoped to their aggregate. Supplying a real
    // membership/branch ID from A while targeting B must not locate or mutate it.
    assert!(matches!(
        shops
            .decide_join_request(owner_b, shop_b.shop_id, pending_a.membership_id, true)
            .await,
        Err(AppError::Shop(ShopDomainError::MembershipRequestNotFound))
    ));
    assert!(matches!(
        shops
            .terminate_membership(owner_b, shop_b.shop_id, manager_membership_a.membership_id)
            .await,
        Err(AppError::Shop(ShopDomainError::MembershipNotFound))
    ));
    assert!(matches!(
        shops
            .deactivate_branch(owner_b, shop_b.shop_id, shop_a.branch_id)
            .await,
        Err(AppError::Shop(ShopDomainError::BranchNotFound))
    ));
    assert!(matches!(
        shops.publish_shop(owner_a, shop_b.shop_id).await,
        Err(AppError::Shop(ShopDomainError::Forbidden))
    ));

    // The actor can review a request in A. Once the owner revokes the grant,
    // an already-issued BARBER access token cannot preserve the old authority:
    // every new command reloads the current Shop aggregate state.
    shops
        .decide_join_request(manager_user, shop_a.shop_id, pending_a.membership_id, true)
        .await
        .expect("active tenant A manager can review tenant A request");
    shops
        .revoke_manager_grant(owner_a, shop_a.shop_id, manager_invitation.manager_grant_id)
        .await
        .expect("tenant A owner revokes manager grant");

    assert!(matches!(
        shops
            .decide_join_request(
                manager_user,
                shop_a.shop_id,
                pending_a_after_revocation.membership_id,
                true,
            )
            .await,
        Err(AppError::Shop(ShopDomainError::Forbidden))
    ), "revoked manager authority must no longer authorize a new command");

    // Branch assignments are scoped to both the shop and the member's
    // membership in that shop. The multi-shop barber sees one assignment per
    // shop, never an assignment from the other aggregate.
    let assignment_a = shops
        .request_branch_assignment(manager_user, shop_a.shop_id, shop_a.branch_id)
        .await
        .expect("manager remains a member and can request an assignment in A");
    shops
        .decide_branch_assignment(owner_a, shop_a.shop_id, assignment_a.assignment_id, true)
        .await
        .expect("tenant A owner approves assignment");

    let assignment_b = shops
        .request_branch_assignment(manager_user, shop_b.shop_id, shop_b.branch_id)
        .await
        .expect("ordinary member can request an assignment in B");
    assert!(matches!(
        shops
            .decide_branch_assignment(owner_b, shop_b.shop_id, assignment_a.assignment_id, true)
            .await,
        Err(AppError::Shop(ShopDomainError::BranchAssignmentNotFound))
    ), "an assignment ID from tenant A must not be resolved in tenant B");
    shops
        .decide_branch_assignment(owner_b, shop_b.shop_id, assignment_b.assignment_id, true)
        .await
        .expect("tenant B owner approves assignment");

    let assignments_a = shops
        .list_my_branch_assignments(manager_user, shop_a.shop_id)
        .await
        .expect("list only the member's tenant A assignments");
    let assignments_b = shops
        .list_my_branch_assignments(manager_user, shop_b.shop_id)
        .await
        .expect("list only the member's tenant B assignments");
    assert_eq!(assignments_a.len(), 1);
    assert_eq!(assignments_a[0].assignment_id, assignment_a.assignment_id);
    assert_eq!(assignments_b.len(), 1);
    assert_eq!(assignments_b[0].assignment_id, assignment_b.assignment_id);

    assert!(
        shops
            .list_branch_assignments_for_manager(manager_user, shop_b.shop_id)
            .await
            .expect("tenant B manager assignment query remains actor-scoped")
            .is_empty(),
        "the member's own assignment must not grant the manager roster endpoint"
    );

    // The pending manager grant belongs to B and is deliberately not accepted
    // by the A manager. It remains visible only through the owner-scoped B query.
    assert_eq!(
        manager_b_invitation.shop_id,
        shop_b.shop_id
    );
}
