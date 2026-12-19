use axum::{
    Json,
    http::HeaderMap,
    extract::{Path, State, rejection::JsonRejection},
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::shop::{
            BranchCreatedResponse, CreateShopBranchRequest, CreateShopRequest, ShopCreatedResponse,
            ShopSummaryResponse,
        },
        http::extractors::auth_context::AuthContext,
        response::ApiResponse,
    },
};

pub async fn list_my_shops(
    State(state): State<AppState>,
    auth: AuthContext,
) -> Result<Json<ApiResponse<Vec<ShopSummaryResponse>>>, AppError> {
    let shops = state
        .shop_app
        .list_for_user(auth.user_id())
        .await?
        .into_iter()
        .map(Into::into)
        .collect();

    Ok(Json(ApiResponse::success(shops)))
}

pub async fn create_my_shop(
    State(state): State<AppState>,
    auth: AuthContext,
    headers: HeaderMap,
    payload: Result<Json<CreateShopRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ShopCreatedResponse>>, AppError> {
    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| uuid::Uuid::parse_str(value).ok())
        .ok_or_else(|| {
            AppError::Validation(vec![Violation {
                pointer: "/headers/idempotency-key".to_string(),
                key: "validation.required",
            }])
        })?;

    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    payload.validate()?;

    let (name, description, first_branch) = payload.into_first_branch();
    let shop = state
        .shop_app
        .create_shop(auth.user_id(), idempotency_key, name, description, first_branch)
        .await?;

    tracing::info!(
        user_id = %auth.user_id(),
        shop_id = %shop.shop_id,
        branch_id = %shop.branch_id,
        "shop draft created"
    );

    Ok(Json(ApiResponse::success(shop.into())))
}

pub async fn create_shop_branch(
    State(state): State<AppState>,
    auth: AuthContext,
    Path(shop_id): Path<uuid::Uuid>,
    payload: Result<Json<CreateShopBranchRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<BranchCreatedResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    payload.validate()?;

    let branch = state
        .shop_app
        .add_branch(
            auth.user_id(),
            shop_id,
            payload.display_name,
            payload.address,
            payload.latitude,
            payload.longitude,
            payload.location_confirmed,
        )
        .await?;

    Ok(Json(ApiResponse::success((shop_id, branch).into())))
}

pub async fn deactivate_shop_branch(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((shop_id, branch_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .deactivate_branch(auth.user_id(), shop_id, branch_id)
        .await?;

    Ok(Json(ApiResponse::success(())))
}

pub async fn reactivate_shop_branch(
    State(state): State<AppState>,
    auth: AuthContext,
    Path((shop_id, branch_id)): Path<(uuid::Uuid, uuid::Uuid)>,
) -> Result<Json<ApiResponse<()>>, AppError> {
    state
        .shop_app
        .reactivate_branch(auth.user_id(), shop_id, branch_id)
        .await?;

    Ok(Json(ApiResponse::success(())))
}
