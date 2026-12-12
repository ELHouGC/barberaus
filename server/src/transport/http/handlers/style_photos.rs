use std::sync::Arc;

use axum::{
    Json,
    extract::{RawQuery, State},
};

use crate::{
    application::{
        error::AppError,
        services::style_photo_catalog::StylePhotoCatalogService,
    },
    transport::{
        dto::style_photos::{
            StyleCollectionResponse, StylePhotoResponse, collection_key_from_query,
        },
        response::ApiResponse,
    },
};

pub async fn get_style_collections(
    State(catalog): State<Arc<StylePhotoCatalogService>>,
) -> Result<Json<ApiResponse<Vec<StyleCollectionResponse>>>, AppError> {
    let collections = catalog.list_active_collections().await?;
    let response = collections
        .into_iter()
        .map(|collection| StyleCollectionResponse {
            collection_key: collection.collection_key,
            display_name: collection.display_name,
        })
        .collect();

    Ok(Json(ApiResponse::success(response)))
}

pub async fn get_style_photos(
    State(catalog): State<Arc<StylePhotoCatalogService>>,
    RawQuery(query): RawQuery,
) -> Result<Json<ApiResponse<Vec<StylePhotoResponse>>>, AppError> {
    let collection_key = collection_key_from_query(query.as_deref())?;
    let photos = catalog.list_active_photos(&collection_key).await?;
    let response = photos
        .into_iter()
        .map(|photo| StylePhotoResponse {
            photo_id: photo.photo_id,
            image_url: photo.image_url,
            alt_text: photo.alt_text,
            tag_keys: photo.tag_keys,
        })
        .collect();

    Ok(Json(ApiResponse::success(response)))
}
