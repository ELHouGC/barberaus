// auth_handlers.rs
//
// Handlers extract input, invoke one application operation, and map its result
// into the HTTP contract. The server resolves profile capability from the DB;
// no client-supplied ownership or workspace value is trusted.

use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use uuid::Uuid;

use crate::{
    application::error::{AccessError, AppError},
    domain::user::active_workspace::ActiveWorkspace,
    infrastructure::redis::session_management,
    state::AppState,
    transport::{
        dto::auth::{
            AuthResponse, LoginRequest, MessageResponse, ResendVerificationRequest, Session,
            SignupRequest, SignupResponse, SwitchWorkspaceRequest, UserPayload, VerifyEmailRequest,
        },
        http::{auth_cookies, extractors::auth_context::AuthContext},
        middlewares::refresh_token::RefreshToken,
        response::ApiResponse,
    },
};

type SessionReply = (HeaderMap, Json<ApiResponse<AuthResponse>>);

fn session_reply(session: Session, has_barber_profile: bool) -> Result<SessionReply, AppError> {
    let headers = auth_cookies::create_refresh_cookie(&session.refresh_token)?;

    Ok((
        headers,
        Json(ApiResponse::success(AuthResponse {
            access_token: session.access_token,
            token_type: session.token_type,
            user: UserPayload {
                user_id: session.user_id,
                has_barber_profile,
                active_workspace: session.active_workspace,
            },
        })),
    ))
}

async fn open_client_session(state: &AppState, user_id: Uuid) -> Result<SessionReply, AppError> {
    let has_barber_profile = state.auth_app.owns_barber_profile(user_id).await?;
    let session = session_management::create_session(
        &state.redis_pool,
        user_id,
        ActiveWorkspace::Client,
        &state.config.jwt_secret,
    )
    .await?;

    session_reply(session, has_barber_profile)
}

pub async fn signup(
    State(state): State<AppState>,
    Json(payload): Json<SignupRequest>,
) -> Result<Json<ApiResponse<SignupResponse>>, AppError> {
    payload.validate()?;
    let res = state.auth_app.signup(payload).await?;
    Ok(Json(ApiResponse::success(res)))
}

pub async fn verify_email(
    State(state): State<AppState>,
    Json(payload): Json<VerifyEmailRequest>,
) -> Result<SessionReply, AppError> {
    let user_id = state.auth_app.verify_email(payload).await?;
    open_client_session(&state, user_id).await
}

pub async fn resend_verification(
    State(state): State<AppState>,
    Json(payload): Json<ResendVerificationRequest>,
) -> Result<Json<ApiResponse<MessageResponse>>, AppError> {
    let res = state.auth_app.resend_verification(payload).await?;
    Ok(Json(ApiResponse::success(res)))
}

pub async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<SessionReply, AppError> {
    let user_id = state.auth_app.login(payload).await?;
    let reply = open_client_session(&state, user_id).await?;

    tracing::info!(user_id = %user_id, "user logged in");

    Ok(reply)
}

pub async fn logout(
    State(state): State<AppState>,
    auth: AuthContext,
    refresh_token: RefreshToken,
) -> Result<(HeaderMap, Json<&'static str>), AppError> {
    session_management::terminate_session(
        &state.redis_pool,
        auth.user_id(),
        auth.jti(),
        auth.exp(),
        Some(refresh_token.as_str()),
    )
    .await?;

    tracing::info!(user_id = %auth.user_id(), "user logged out");

    Ok((
        auth_cookies::clear_refresh_cookie(),
        Json("Successfully logged out"),
    ))
}

pub async fn refresh_token(
    State(state): State<AppState>,
    refresh_token: RefreshToken,
) -> Result<SessionReply, AppError> {
    let user_id =
        session_management::refresh_user_id(&state.redis_pool, refresh_token.as_str()).await?;
    if state.account_deletion.is_deletion_blocked(user_id).await? {
        return Err(AppError::Auth(
            crate::application::error::AuthError::InvalidToken,
        ));
    }
    let has_barber_profile = state.auth_app.owns_barber_profile(user_id).await?;

    let session = session_management::rotate_session(
        &state.redis_pool,
        refresh_token.as_str(),
        &state.config.jwt_secret,
    )
    .await?;
    tracing::info!("session rotated");

    session_reply(session, has_barber_profile)
}

pub async fn delete_my_account(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<(StatusCode, HeaderMap), AppError> {
    state
        .account_deletion
        .delete_account(auth.user_id())
        .await?;
    Ok((StatusCode::NO_CONTENT, auth_cookies::clear_refresh_cookie()))
}

pub async fn switch_workspace(
    State(state): State<AppState>,
    auth: AuthContext,
    refresh_token: RefreshToken,
    Json(payload): Json<SwitchWorkspaceRequest>,
) -> Result<SessionReply, AppError> {
    let user_id = auth.user_id();
    let target_workspace = payload.workspace;
    let has_barber_profile = state.auth_app.owns_barber_profile(user_id).await?;

    if target_workspace == ActiveWorkspace::Barber && !has_barber_profile {
        return Err(AppError::Access(AccessError::Forbidden));
    }

    // This atomically consumes the current refresh credential, blacklists the
    // current access token and issues a new session in the requested workspace.
    let session = session_management::switch_workspace(
        &state.redis_pool,
        user_id,
        auth.active_workspace(),
        target_workspace,
        auth.jti(),
        auth.exp(),
        refresh_token.as_str(),
        &state.config.jwt_secret,
    )
    .await?;

    tracing::info!(
        user_id = %user_id,
        workspace = ?target_workspace,
        "active workspace changed"
    );

    session_reply(session, has_barber_profile)
}
