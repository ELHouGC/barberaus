use axum::{
    Json,
    extract::{Query, State, rejection::QueryRejection},
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::notifications::{
            ListNotificationsQuery, MarkNotificationReadResponse, NotificationPageResponse,
            UnreadCountResponse,
        },
        http::extractors::auth_context::AuthContext,
        response::ApiResponse,
    },
};

pub async fn list_my_notifications(
    State(state): State<AppState>,
    auth: AuthContext,
    query: Result<Query<ListNotificationsQuery>, QueryRejection>,
) -> Result<Json<ApiResponse<NotificationPageResponse>>, AppError> {
    let Query(query) = query.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/query".to_string(),
            key: "validation.invalid_query",
        }])
    })?;
    let (cursor, page_size) = query.into_filter()?;

    let page = state
        .notification_app
        .list_for_user(auth.user_id(), auth.active_workspace(), cursor, page_size)
        .await?;

    Ok(Json(ApiResponse::success(page.into())))
}

pub async fn get_my_notification_unread_count(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<UnreadCountResponse>>, AppError> {
    let unread_count = state
        .notification_app
        .unread_count(auth.user_id(), auth.active_workspace())
        .await?;

    Ok(Json(ApiResponse::success(UnreadCountResponse {
        unread_count,
    })))
}

pub async fn mark_my_notification_read(
    State(state): State<AppState>,
    auth: AuthContext,
    axum::extract::Path(notification_id): axum::extract::Path<uuid::Uuid>,
) -> Result<Json<ApiResponse<MarkNotificationReadResponse>>, AppError> {
    state
        .notification_app
        .mark_read(auth.user_id(), auth.active_workspace(), notification_id)
        .await?;

    Ok(Json(ApiResponse::success(MarkNotificationReadResponse {
        notification_id,
        is_read: true,
    })))
}
