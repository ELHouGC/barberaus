use std::collections::BTreeMap;

use async_trait::async_trait;

use super::repo_error::RepoError;

pub type LocalizedText = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyleCollection {
    pub collection_key: String,
    pub display_name: LocalizedText,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StylePhoto {
    pub photo_id: String,
    pub image_url: String,
    pub alt_text: LocalizedText,
    pub tag_keys: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedPhotoTags {
    pub photo_id: String,
    pub tag_keys: Vec<String>,
}

/// Storage contract for the read-only haircut reference catalog.
///
/// This port deliberately knows nothing about Axum or CQRS. It reads catalog
/// facts; the application service validates requests and turns photo IDs into
/// the semantic tags consumed by the existing profile command.
#[async_trait]
pub trait StylePhotoCatalogRepository: Send + Sync {
    async fn list_active_collections(&self) -> Result<Vec<StyleCollection>, RepoError>;

    /// None means the collection does not exist or is inactive.
    /// An empty Some(vec![]) is a valid active collection with no photos.
    async fn list_active_photos(
        &self,
        collection_key: &str,
    ) -> Result<Option<Vec<StylePhoto>>, RepoError>;

    /// Returns only active photos that belong to at least one active collection.
    /// IDs absent from the result are unknown, inactive, or no longer selectable.
    async fn resolve_active_photo_tags(
        &self,
        photo_ids: &[String],
    ) -> Result<Vec<ResolvedPhotoTags>, RepoError>;
}
