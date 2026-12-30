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
        .route(
            "/api/v1/style-photos/collections",
            get(get_style_collections),
        )
        .route("/api/v1/style-photos", get(get_style_photos))
        .with_state(catalog)
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use async_trait::async_trait;
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode},
    };
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::application::{
        ports::{
            repo_error::RepoError,
            style_photo_catalog_repository::{
                ResolvedPhotoTags, StyleCollection, StylePhoto, StylePhotoCatalogRepository,
            },
        },
        services::style_photo_catalog::StylePhotoCatalogService,
    };

    use super::create_router;

    struct FakeCatalog;

    #[async_trait]
    impl StylePhotoCatalogRepository for FakeCatalog {
        async fn list_active_collections(&self) -> Result<Vec<StyleCollection>, RepoError> {
            Ok(vec![StyleCollection {
                collection_key: "gents".to_string(),
                display_name: BTreeMap::from([
                    ("en".to_string(), "Gents".to_string()),
                    ("fr".to_string(), "Hommes".to_string()),
                ]),
            }])
        }

        async fn list_active_photos(
            &self,
            collection_key: &str,
        ) -> Result<Option<Vec<StylePhoto>>, RepoError> {
            if collection_key != "gents" {
                return Ok(None);
            }

            Ok(Some(vec![StylePhoto {
                photo_id: "gents-fade".to_string(),
                image_url: "https://example.test/fade.jpg".to_string(),
                alt_text: BTreeMap::from([
                    ("en".to_string(), "Fade haircut".to_string()),
                    ("fr".to_string(), "Coupe dégradée".to_string()),
                ]),
                tag_keys: vec!["fade".to_string()],
            }]))
        }

        async fn resolve_active_photo_tags(
            &self,
            _photo_ids: &[String],
        ) -> Result<Vec<ResolvedPhotoTags>, RepoError> {
            Ok(Vec::new())
        }
    }

    fn app() -> axum::Router {
        create_router(Arc::new(StylePhotoCatalogService::new(Arc::new(
            FakeCatalog,
        ))))
    }

    async fn response_json(response: axum::response::Response) -> Value {
        let body = to_bytes(response.into_body(), usize::MAX).await.unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn collections_endpoint_is_public_and_localized() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/style-photos/collections")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let json = response_json(response).await;
        assert_eq!(json["success"], true);
        assert_eq!(json["data"][0]["collection_key"], "gents");
        assert_eq!(json["data"][0]["display_name"]["fr"], "Hommes");
    }

    #[tokio::test]
    async fn photo_endpoint_returns_stable_ids_and_semantic_tags() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/style-photos?category=gents")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let json = response_json(response).await;
        assert_eq!(json["data"][0]["photo_id"], "gents-fade");
        assert_eq!(
            json["data"][0]["image_url"],
            "https://example.test/fade.jpg"
        );
        assert_eq!(json["data"][0]["alt_text"]["fr"], "Coupe dégradée");
        assert_eq!(json["data"][0]["tag_keys"][0], "fade");
    }

    #[tokio::test]
    async fn unknown_collection_uses_standard_validation_response() {
        let response = app()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/style-photos?category=unknown")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let json = response_json(response).await;
        assert_eq!(json["code"], "INVALID_INPUT");
        assert_eq!(json["errors"][0]["pointer"], "/category");
    }
}
