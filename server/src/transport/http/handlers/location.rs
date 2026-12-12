use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::location::{ReverseLocationRequest, ReverseLocationResponse},
        http::extractors::auth_context::AuthContext,
        response::ApiResponse,
    },
};

pub async fn handle_reverse_location(
    State(state): State<AppState>,
    _auth: AuthContext,
    payload: Result<Json<ReverseLocationRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ReverseLocationResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    let request = payload.validate()?;

    let resolved = state
        .location_resolution
        .reverse(request.latitude, request.longitude)
        .await?;

    Ok(Json(ApiResponse::success(resolved.into())))
}
