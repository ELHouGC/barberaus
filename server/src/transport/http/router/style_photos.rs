use std::sync::Arc;

use axum::{Router, routing::get};

use crate::{
    application::services::style_photo_catalog::StylePhotoCatalogService,
    transport::http::handlers::style_photos::{get_style_collections, get_style_photos},
};

/// Public read-only catalog routes. Authentication is only required when a
/// client submits selected photo IDs to the protected profile-preferences route.
pub fn create_router(catalog: Arc<StylePhotoCatalogService>) -> Router {
    Router::new()
        .route("/api/v1/style-photos/collections", get(get_style_collections))
        .route("/api/v1/style-photos", get(get_style_photos))
        .with_state(catalog)
}
