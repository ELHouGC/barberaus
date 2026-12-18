use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::shop::{create_my_shop, list_my_shops},
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    Router::new()
        .route(
            "/api/v1/me/shops",
            get(list_my_shops).post(create_my_shop),
        )
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            require_auth,
        ))
        .with_state(app_state)
}
