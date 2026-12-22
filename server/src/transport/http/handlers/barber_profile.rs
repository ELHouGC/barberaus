use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::barber_profile::{
            BarberMobileServiceAreaResponse, BarberProfileResponse, BarberSpecialtyResponse,
            CreateBarberProfileRequest, SetMobileServiceAreasRequest,
        },
        http::extractors::auth_context::AuthContext,
        response::ApiResponse,
    },
};

pub async fn list_barber_specialties(
    State(state): State<AppState>,
) -> Result<Json<ApiResponse<Vec<BarberSpecialtyResponse>>>, AppError> {
    let specialties = state
        .barber_profile_app
        .list_active_specialties()
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(specialties)))
}

pub async fn get_my_barber_profile(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Option<BarberProfileResponse>>>, AppError> {
    let profile = state
        .barber_profile_app
        .get_owned_profile(auth.user_id())
        .await?
        .map(Into::into);

    Ok(Json(ApiResponse::success(profile)))
}

pub async fn get_my_mobile_service_areas(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<BarberMobileServiceAreaResponse>>>, AppError> {
    let areas = state
        .barber_profile_app
        .list_owned_mobile_service_areas(auth.user_id())
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(areas)))
}

pub async fn set_my_mobile_service_areas(
    State(state): State<AppState>,
    auth: AuthContext,
    payload: Result<Json<SetMobileServiceAreasRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<Vec<BarberMobileServiceAreaResponse>>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    let selected_areas = payload.validate()?;

    let areas = state
        .barber_profile_app
        .set_owned_mobile_service_areas(auth.user_id(), selected_areas)
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(areas)))
}

pub async fn create_my_barber_profile(
    State(state): State<AppState>,
    auth: AuthContext,
    payload: Result<Json<CreateBarberProfileRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<BarberProfileResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    payload.validate()?;

    let profile = state
        .barber_profile_app
        .create_profile(auth.user_id(), payload.display_name, payload.specialties)
        .await?;

    tracing::info!(
        user_id = %auth.user_id(),
        barber_id = %profile.barber_id,
        "owned barber profile created"
    );

    Ok(Json(ApiResponse::success(profile.into())))
}
