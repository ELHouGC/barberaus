use axum::{
    Router, middleware,
    routing::{get, post},
};

use crate::{
    state::AppState,
    transport::{
        http::handlers::notifications::{
            get_my_notification_unread_count, list_my_notifications, mark_my_notification_read,
            stream_my_notifications,
        },
        middlewares::auth::require_auth,
    },
};

pub fn create_router(app_state: AppState) -> Router {
    Router::new()
        .route("/api/v1/me/notifications", get(list_my_notifications))
        .route(
            "/api/v1/me/notifications/stream",
            get(stream_my_notifications),
        )
        .route(
            "/api/v1/me/notifications/unread-count",
            get(get_my_notification_unread_count),
        )
        .route(
            "/api/v1/me/notifications/{notification_id}/read",
            post(mark_my_notification_read),
        )
        .route_layer(middleware::from_fn_with_state(
            app_state.clone(),
            require_auth,
        ))
        .with_state(app_state)
}
