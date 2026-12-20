use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::shop::{
            accept_shop_invitation, approve_shop_join_request, create_my_shop, create_shop_branch,
            decline_shop_invitation, deactivate_shop_branch, invite_shop_barber, list_my_shops,
            list_my_shop_invitations, list_pending_shop_join_requests, reactivate_shop_branch,
            reject_shop_join_request, submit_shop_join_request, withdraw_shop_join_request,
        },
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    Router::new()
        .route("/api/v1/me/shops", get(list_my_shops).post(create_my_shop))
        .route(
            "/api/v1/shops/{shop_id}/join-requests",
            post(submit_shop_join_request),
        )
        .route(
            "/api/v1/shops/{shop_id}/join-requests/{membership_id}/withdraw",
            post(withdraw_shop_join_request),
        )
        .route(
            "/api/v1/me/shop-invitations",
            get(list_my_shop_invitations),
        )
        .route(
            "/api/v1/me/shops/{shop_id}/invitations",
            post(invite_shop_barber),
        )        .route(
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
            "/api/v1/me/shops/{shop_id}/join-requests",
            get(list_pending_shop_join_requests),
        )        .route(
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
