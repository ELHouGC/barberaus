use std::{
    convert::Infallible,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json,
    extract::{Query, State, rejection::QueryRejection},
    http::{HeaderName, HeaderValue, header},
    response::{
        IntoResponse, Response,
        sse::{Event, Sse},
    },
};
use deadpool_redis::{Pool as RedisPool, redis::cmd};
use futures_util::{StreamExt, stream};
use tokio::{
    sync::broadcast::error::RecvError,
    time::{Instant, sleep_until},
};

use crate::{
    application::{
        error::{AppError, AuthError, Violation},
        services::{
            account_deletion::AccountDeletionService,
            notification_realtime_hub::NotificationRealtimeEvent,
        },
    },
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

/// Authenticated foreground stream. The first event tells the client to
/// synchronize its durable inbox; subsequent events contain notification IDs
/// only. The active workspace is taken exclusively from the authenticated JWT.
pub async fn stream_my_notifications(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Response, AppError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let remaining_seconds = (auth.exp() as u64).saturating_sub(now);
    if remaining_seconds == 0 {
        return Err(AppError::Auth(AuthError::TokenExpired));
    }

    let stream_state = NotificationSseState {
        subscription: state
            .notification_realtime_hub
            .subscribe(auth.user_id(), auth.active_workspace()),
        redis_pool: state.redis_pool.clone(),
        account_deletion: Arc::clone(&state.account_deletion),
        user_id: auth.user_id(),
        jti: auth.jti().to_owned(),
        expires_at: Instant::now() + Duration::from_secs(remaining_seconds),
        next_auth_check_at: Instant::now() + Duration::from_secs(30),
    };

    let notification_stream = stream::unfold(stream_state, |mut stream_state| async move {
        tokio::select! {
            _ = sleep_until(stream_state.expires_at) => None,
            _ = sleep_until(stream_state.next_auth_check_at) => {
                let session_is_active = tokio::time::timeout(
                    Duration::from_secs(5),
                    stream_token_is_active(
                        &stream_state.redis_pool,
                        &stream_state.account_deletion,
                        stream_state.user_id,
                        &stream_state.jti,
                    ),
                )
                .await
                .unwrap_or(false);

                if !session_is_active {
                    tracing::info!(
                        "Closing notification SSE stream because its session is no longer active"
                    );
                    None
                } else {
                    stream_state.next_auth_check_at =
                        Instant::now() + Duration::from_secs(30);
                    Some((
                        Ok::<Event, Infallible>(Event::default().comment("keep-alive")),
                        stream_state,
                    ))
                }
            }
            notification = stream_state.subscription.recv() => {
                match notification {
                    Ok(NotificationRealtimeEvent::Notification { notification_id }) => {
                        let data = format!(
                            r#"{{"notification_id":"{}"}}"#,
                            notification_id
                        );
                        Some((
                            Ok::<Event, Infallible>(
                                Event::default()
                                    .id(notification_id.to_string())
                                    .event("notification")
                                    .data(data),
                            ),
                            stream_state,
                        ))
                    }
                    Ok(NotificationRealtimeEvent::ResyncRequired) => Some((
                        Ok::<Event, Infallible>(
                            Event::default()
                                .event("resync")
                                .data(r#"{"resync_required":true,"reason":"redis_reconnected"}"#),
                        ),
                        stream_state,
                    )),
                    Err(RecvError::Lagged(skipped)) => {
                        // The bounded local queue can lag under load. Never try
                        // to replay from memory; instruct the client to recover
                        // from the authoritative PostgreSQL inbox instead.
                        let data = format!(
                            r#"{{"resync_required":true,"skipped":{skipped}}}"#
                        );
                        Some((
                            Ok::<Event, Infallible>(
                                Event::default().event("resync").data(data),
                            ),
                            stream_state,
                        ))
                    }
                    Err(RecvError::Closed) => None,
                }
            }
        }
    });

    let ready_stream = stream::once(async {
        Ok::<Event, Infallible>(
            Event::default()
                .event("ready")
                .data(r#"{"sync_required":true}"#),
        )
    });
    let mut response = Sse::new(ready_stream.chain(notification_stream)).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    response.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );

    Ok(response)
}

struct NotificationSseState {
    subscription:
        crate::application::services::notification_realtime_hub::NotificationRealtimeSubscription,
    redis_pool: RedisPool,
    account_deletion: Arc<AccountDeletionService>,
    user_id: uuid::Uuid,
    jti: String,
    expires_at: Instant,
    next_auth_check_at: Instant,
}

/// Re-check the blacklist while a stream is open. A Redis outage fails closed:
/// the client reconnects through the normal authenticated HTTP path.
async fn stream_token_is_active(
    redis_pool: &RedisPool,
    account_deletion: &AccountDeletionService,
    user_id: uuid::Uuid,
    jti: &str,
) -> bool {
    let mut connection = match redis_pool.get().await {
        Ok(connection) => connection,
        Err(error) => {
            tracing::warn!(error = %error, "Closing notification SSE stream because Redis is unavailable");
            return false;
        }
    };

    let is_blacklisted: bool = match cmd("EXISTS")
        .arg(format!("token_blacklist:{jti}"))
        .query_async(&mut connection)
        .await
    {
        Ok(is_blacklisted) => is_blacklisted,
        Err(error) => {
            tracing::warn!(error = %error, "Closing notification SSE stream because session revocation could not be checked");
            return false;
        }
    };

    if is_blacklisted {
        return false;
    }

    match account_deletion.is_deletion_blocked(user_id).await {
        Ok(is_blocked) => !is_blocked,
        Err(error) => {
            tracing::warn!(
                error = %error,
                "Closing notification SSE stream because account status could not be verified"
            );
            false
        }
    }
}
