use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::shop::{
            accept_shop_invitation, accept_shop_manager_invitation, accept_shop_ownership_transfer,
            approve_shop_join_request, cancel_shop_manager_invitation, close_shop, create_my_shop,
            create_shop_branch, deactivate_shop_branch, decline_shop_invitation,
            decline_shop_manager_invitation, invite_shop_barber, invite_shop_manager, leave_shop,
            list_my_pending_ownership_transfers, list_my_shop_invitations,
            list_my_shop_manager_invitations, list_my_shops, list_my_shop_branch_assignments,
            list_pending_shop_join_requests, list_shop_branch_assignments, list_shop_manager_grants,
            list_shop_members, propose_shop_ownership_transfer,
            publish_shop, reactivate_shop_branch, reject_shop_branch_assignment,
            reject_shop_join_request, reject_shop_ownership_transfer, reopen_shop,
            request_shop_branch_assignment, revoke_shop_manager_grant,
            set_shop_visibility, submit_shop_join_request, terminate_shop_membership,
            withdraw_shop_branch_assignment, withdraw_shop_join_request, withdraw_shop_ownership_transfer,
            approve_shop_branch_assignment, end_shop_branch_assignment,
        },
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    Router::new()
        .route("/api/v1/me/shops", get(list_my_shops).post(create_my_shop))
        .route(
            "/api/v1/me/ownership-transfers",
            get(list_my_pending_ownership_transfers),
        )
        .route(
            "/api/v1/shops/{shop_id}/branches/{branch_id}/assignments",
            post(request_shop_branch_assignment),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/branch-assignments",
            get(list_shop_branch_assignments),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/my-branch-assignments",
            get(list_my_shop_branch_assignments),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/branch-assignments/{assignment_id}/approve",
            post(approve_shop_branch_assignment),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/branch-assignments/{assignment_id}/reject",
            post(reject_shop_branch_assignment),
        )
        .route(
            "/api/v1/shops/{shop_id}/branch-assignments/{assignment_id}/withdraw",
            post(withdraw_shop_branch_assignment),
        )
        .route(
            "/api/v1/shops/{shop_id}/branch-assignments/{assignment_id}/end",
            post(end_shop_branch_assignment),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/ownership-transfers",
            post(propose_shop_ownership_transfer),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/ownership-transfers/{transfer_id}/accept",
            post(accept_shop_ownership_transfer),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/ownership-transfers/{transfer_id}/reject",
            post(reject_shop_ownership_transfer),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/ownership-transfers/{transfer_id}/withdraw",
            post(withdraw_shop_ownership_transfer),
        )
        .route(
            "/api/v1/shops/{shop_id}/join-requests",
            post(submit_shop_join_request),
        )
        .route(
            "/api/v1/shops/{shop_id}/join-requests/{membership_id}/withdraw",
            post(withdraw_shop_join_request),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/memberships/{membership_id}/terminate",
            post(terminate_shop_membership),
        )
        .route("/api/v1/me/shops/{shop_id}/leave", post(leave_shop))
        .route("/api/v1/me/shop-invitations", get(list_my_shop_invitations))
        .route(
            "/api/v1/me/shops/{shop_id}/invitations",
            post(invite_shop_barber),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/invitations/{membership_id}/accept",
            post(accept_shop_invitation),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/invitations/{membership_id}/decline",
            post(decline_shop_invitation),
        )
        .route(
            "/api/v1/me/shop-manager-invitations",
            get(list_my_shop_manager_invitations),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/manager-invitations",
            post(invite_shop_manager),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/manager-invitations/{manager_grant_id}/accept",
            post(accept_shop_manager_invitation),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/manager-invitations/{manager_grant_id}/decline",
            post(decline_shop_manager_invitation),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/manager-invitations/{manager_grant_id}/cancel",
            post(cancel_shop_manager_invitation),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/manager-grants",
            get(list_shop_manager_grants),
        )
        .route("/api/v1/me/shops/{shop_id}/members", get(list_shop_members))
        .route(
            "/api/v1/me/shops/{shop_id}/manager-grants/{manager_grant_id}/revoke",
            post(revoke_shop_manager_grant),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/join-requests",
            get(list_pending_shop_join_requests),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/join-requests/{membership_id}/approve",
            post(approve_shop_join_request),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/join-requests/{membership_id}/reject",
            post(reject_shop_join_request),
        )
        .route("/api/v1/me/shops/{shop_id}/publish", post(publish_shop))
        .route(
            "/api/v1/me/shops/{shop_id}/visibility",
            post(set_shop_visibility),
        )
        .route("/api/v1/me/shops/{shop_id}/close", post(close_shop))
        .route("/api/v1/me/shops/{shop_id}/reopen", post(reopen_shop))
        .route(
            "/api/v1/me/shops/{shop_id}/branches",
            post(create_shop_branch),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/branches/{branch_id}/deactivate",
            post(deactivate_shop_branch),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/branches/{branch_id}/reactivate",
            post(reactivate_shop_branch),
        )
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            require_auth,
        ))
        .with_state(app_state)
}
