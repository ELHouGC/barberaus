use axum::{
    Router, middleware,
    routing::{delete, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::auth_handlers::{
            delete_my_account, login, logout, refresh_token, resend_verification, signup,
            switch_workspace, verify_email,
        },
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    let public_routes = Router::new()
        .route("/auth/signup", post(signup))
        .route("/auth/login", post(login))
        .route("/auth/verify-email", post(verify_email))
        .route("/auth/session/refresh", post(refresh_token))
        .route("/auth/resend-verification", post(resend_verification));

    let protected_routes = Router::new()
        .route("/auth/session/logout", post(logout))
        .route("/auth/session/workspace", post(switch_workspace))
        .route("/me/account", delete(delete_my_account))
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            require_auth,
        ));

    Router::new()
        .nest("/api/v1", public_routes)
        .nest("/api/v1", protected_routes)
        .with_state(app_state)
}
