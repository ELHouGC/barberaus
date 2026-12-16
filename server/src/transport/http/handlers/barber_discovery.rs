use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::barber_discovery::{NearbyBarberResponse, SearchBarbersRequest},
        http::extractors::auth_context::AuthContext,
        response::ApiResponse,
    },
};

pub async fn handle_search_barbers(
    State(state): State<AppState>,
    _auth: AuthContext,
    payload: Result<Json<SearchBarbersRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<Vec<NearbyBarberResponse>>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;

    let request = payload.validate()?;
    let results = state
        .barber_discovery
        .search_nearby(
            request.latitude,
            request.longitude,
            request.radius_km,
        )
        .await?;

    Ok(Json(ApiResponse::success(
        results.into_iter().map(Into::into).collect(),
    )))
}
