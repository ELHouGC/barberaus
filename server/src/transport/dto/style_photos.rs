use std::collections::BTreeMap;

use crate::application::error::{AppError, Violation};
use serde::Serialize;

pub type LocalizedText = BTreeMap<String, String>;

pub fn collection_key_from_query(query: Option<&str>) -> Result<String, AppError> {
    let values: Vec<String> = query
        .into_iter()
        .flat_map(|query| url::form_urlencoded::parse(query.as_bytes()))
        .filter(|(key, _)| key == "category")
        .map(|(_, value)| value.into_owned())
        .collect();

    match values.as_slice() {
        [] => Err(category_violation("validation.required")),
        [collection_key] if !collection_key.trim().is_empty() => Ok(collection_key.clone()),
        [_] => Err(category_violation("validation.required")),
        _ => Err(category_violation("validation.duplicate")),
    }
}

fn category_violation(key: &'static str) -> AppError {
    AppError::Validation(vec![Violation {
        pointer: "/category".to_string(),
        key,
    }])
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StyleCollectionResponse {
    pub collection_key: String,
    pub display_name: LocalizedText,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StylePhotoResponse {
    pub photo_id: String,
    pub image_url: String,
    pub alt_text: LocalizedText,
    pub tag_keys: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::{AppError, collection_key_from_query};

    #[test]
    fn accepts_a_single_collection_key() {
        assert_eq!(
            collection_key_from_query(Some("category=gents")).unwrap(),
            "gents"
        );
    }

    #[test]
    fn missing_or_duplicate_collection_key_is_rejected() {
        assert!(matches!(
            collection_key_from_query(None),
            Err(AppError::Validation(_))
        ));
        let Err(AppError::Validation(duplicate)) =
            collection_key_from_query(Some("category=gents&category=all"))
        else {
            panic!("expected a duplicate query error");
        };
        assert_eq!(duplicate[0].key, "validation.duplicate");
    }
}
