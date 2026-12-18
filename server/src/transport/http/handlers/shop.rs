use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::shop::{CreateShopRequest, ShopCreatedResponse, ShopSummaryResponse},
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
    payload: Result<Json<CreateShopRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ShopCreatedResponse>>, AppError> {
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
        .create_shop(auth.user_id(), name, description, first_branch)
        .await?;

    tracing::info!(
        user_id = %auth.user_id(),
        shop_id = %shop.shop_id,
        branch_id = %shop.branch_id,
        "shop draft created"
    );

    Ok(Json(ApiResponse::success(shop.into())))
}
