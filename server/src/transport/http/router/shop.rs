use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::shop::{
            create_my_shop, create_shop_branch, deactivate_shop_branch, list_my_shops,
            reactivate_shop_branch,
        },
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    Router::new()
        .route(
            "/api/v1/me/shops",
            get(list_my_shops).post(create_my_shop),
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
