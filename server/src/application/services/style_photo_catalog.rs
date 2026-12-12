use std::{
    collections::{BTreeSet, HashSet},
    sync::Arc,
};

use crate::{
    application::{
        error::{AppError, Violation},
        ports::style_photo_catalog_repository::{
            StyleCollection, StylePhoto, StylePhotoCatalogRepository,
        },
    },
};

pub struct StylePhotoCatalogService {
    repository: Arc<dyn StylePhotoCatalogRepository>,
}

impl StylePhotoCatalogService {
    pub fn new(repository: Arc<dyn StylePhotoCatalogRepository>) -> Self {
        Self { repository }
    }

    pub async fn list_active_collections(&self) -> Result<Vec<StyleCollection>, AppError> {
        self.repository
            .list_active_collections()
            .await
            .map_err(AppError::from)
    }

    pub async fn list_active_photos(
        &self,
        collection_key: &str,
    ) -> Result<Vec<StylePhoto>, AppError> {
        self.repository
            .list_active_photos(collection_key)
            .await
            .map_err(AppError::from)?
            .ok_or_else(|| {
                AppError::Validation(vec![Violation {
                    pointer: "/category".to_string(),
                    key: "validation.unsupported_category",
                }])
            })
    }

    /// Converts selected illustration IDs to a deterministic semantic tag set.
    ///
    /// The database is the authority for whether a photo is currently active
    /// and selectable. Duplicate request IDs remain validation errors, and
    /// unknown/inactive IDs are rejected before a CQRS command is executed.
    pub async fn resolve_style_ids(
        &self,
        selected_photo_ids: &[String],
    ) -> Result<Vec<String>, AppError> {
        let mut seen = HashSet::new();
        let mut unique_ids = Vec::new();
        let mut violations = Vec::new();

        for (index, photo_id) in selected_photo_ids.iter().enumerate() {
            if seen.insert(photo_id.as_str()) {
                unique_ids.push(photo_id.clone());
            } else {
                violations.push(Violation {
                    pointer: format!("/selected_style_photo_ids/{index}"),
                    key: "validation.duplicate",
                });
            }
        }

        let resolved = self
            .repository
            .resolve_active_photo_tags(&unique_ids)
            .await
            .map_err(AppError::from)?;

        let resolved_ids: HashSet<&str> = resolved
            .iter()
            .filter(|photo| !photo.tag_keys.is_empty())
            .map(|photo| photo.photo_id.as_str())
            .collect();

        for (index, photo_id) in selected_photo_ids.iter().enumerate() {
            if index == 0 || !selected_photo_ids[..index].contains(photo_id) {
                if !resolved_ids.contains(photo_id.as_str()) {
                    violations.push(Violation {
                        pointer: format!("/selected_style_photo_ids/{index}"),
                        key: "validation.unknown_style_photo_id",
                    });
                }
            }
        }

        if !violations.is_empty() {
            return Err(AppError::Validation(violations));
        }

        let mut tag_keys = BTreeSet::new();
        for photo in resolved {
            tag_keys.extend(photo.tag_keys);
        }

        Ok(tag_keys.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use async_trait::async_trait;

    use super::StylePhotoCatalogService;
    use crate::application::{
        error::AppError,
        ports::{
            repo_error::RepoError,
            style_photo_catalog_repository::{
                ResolvedPhotoTags, StyleCollection, StylePhoto, StylePhotoCatalogRepository,
            },
        },
    };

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
            Ok(Some(Vec::new()))
        }

        async fn resolve_active_photo_tags(
            &self,
            photo_ids: &[String],
        ) -> Result<Vec<ResolvedPhotoTags>, RepoError> {
            Ok(photo_ids
                .iter()
                .filter_map(|photo_id| {
                    let tag_keys: Vec<&str> = match photo_id.as_str() {
                        "fade-photo" => vec!["fade", "short"],
                        "crop-photo" => vec!["crop", "short"],
                        "untagged-photo" => Vec::new(),
                        _ => return None,
                    };
                    Some(ResolvedPhotoTags {
                        photo_id: photo_id.clone(),
                        tag_keys: tag_keys.into_iter().map(str::to_string).collect(),
                    })
                })
                .collect())
        }
    }

    fn service() -> StylePhotoCatalogService {
        StylePhotoCatalogService::new(Arc::new(FakeCatalog))
    }

    #[tokio::test]
    async fn resolves_photo_ids_to_sorted_unique_semantic_tags() {
        let ids = vec!["fade-photo".to_string(), "crop-photo".to_string()];
        assert_eq!(
            service().resolve_style_ids(&ids).await.unwrap(),
            vec!["crop".to_string(), "fade".to_string(), "short".to_string()]
        );
    }

    #[tokio::test]
    async fn duplicate_photo_ids_are_rejected() {
        let ids = vec!["fade-photo".to_string(), "fade-photo".to_string()];
        let Err(AppError::Validation(errors)) = service().resolve_style_ids(&ids).await else {
            panic!("expected a validation error");
        };
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].pointer, "/selected_style_photo_ids/1");
        assert_eq!(errors[0].key, "validation.duplicate");
    }

    #[tokio::test]
    async fn unknown_or_inactive_photo_ids_are_rejected() {
        let ids = vec!["retired-photo".to_string()];
        let Err(AppError::Validation(errors)) = service().resolve_style_ids(&ids).await else {
            panic!("expected a validation error");
        };
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].pointer, "/selected_style_photo_ids/0");
        assert_eq!(errors[0].key, "validation.unknown_style_photo_id");
    }


    #[tokio::test]
    async fn photo_without_active_semantic_tags_is_not_selectable() {
        let ids = vec!["untagged-photo".to_string()];
        let Err(AppError::Validation(errors)) = service().resolve_style_ids(&ids).await else {
            panic!("expected a validation error");
        };
        assert_eq!(errors[0].pointer, "/selected_style_photo_ids/0");
        assert_eq!(errors[0].key, "validation.unknown_style_photo_id");
    }

    #[tokio::test]
    async fn inactive_collections_are_reported_as_validation_errors() {
        let Err(AppError::Validation(errors)) = service().list_active_photos("retired").await else {
            panic!("expected a validation error");
        };
        assert_eq!(errors[0].pointer, "/category");
        assert_eq!(errors[0].key, "validation.unsupported_category");
    }
}
