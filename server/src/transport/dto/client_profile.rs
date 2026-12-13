use crate::{
    application::error::{AppError, Violation},
    domain::user::value_objects::{AvatarUpload, CropCoordinates},
    transport::dto::avatar_url::{AvatarPolicy, AvatarUrl, AvatarUrlError},
};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::views::unified_user_view::ClientProfileViewSection;

#[derive(Debug, Deserialize)]
pub struct UpdateAvatarRequest {
    pub asset_id: Uuid,
    pub avatar_url: String,
    pub crop_coordinates: CropCoordinates,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStylePreferencesRequest {
    pub selected_style_photo_ids: Option<Vec<String>>,
}

impl UpdateStylePreferencesRequest {
    pub fn selected_photo_ids(self) -> Result<Vec<String>, AppError> {
        self.selected_style_photo_ids.ok_or_else(|| {
            AppError::Validation(vec![Violation {
                pointer: "/selected_style_photo_ids".to_string(),
                key: "validation.required",
            }])
        })
    }
}

#[derive(Debug, Serialize)]
pub struct StylePreferencesResponse {
    pub selected_styles: Vec<String>,
}

/// Persisted fields the client can safely restore from its client-profile view.
///
/// The profile currently stores semantic style tags, not the original style-photo
/// identifiers. Keep them as tags; they cannot be losslessly converted back to
/// the exact photo cards selected by the user.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClientProfileResponse {
    pub is_initialized: bool,
    pub avatar: Option<ClientProfileAvatarResponse>,
    pub selected_styles: Vec<String>,
    #[serde(default)]
    pub followed_barber_ids: Vec<Uuid>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ClientProfileAvatarResponse {
    pub asset_id: Uuid,
    pub avatar_url: String,
    pub crop_coordinates: CropCoordinates,
}

impl From<ClientProfileViewSection> for ClientProfileResponse {
    fn from(profile: ClientProfileViewSection) -> Self {
        let avatar = profile.avatar.and_then(|avatar| {
            Some(ClientProfileAvatarResponse {
                asset_id: avatar.asset_id,
                avatar_url: avatar.avatar_url?,
                crop_coordinates: avatar.crop_cordinate,
            })
        });

        Self {
            is_initialized: profile.is_initialized,
            avatar,
            selected_styles: profile.selected_styles,
            followed_barber_ids: profile.followed_barber_ids,
        }
    }
}

impl UpdateAvatarRequest {
    pub fn validate(self, expected_cloud_name: &str, user: Uuid) -> Result<AvatarUpload, AppError> {
        let policy = AvatarPolicy {
            cloud_name: expected_cloud_name,
            owner: user,
        };

        let avatar_url = AvatarUrl::parse(&self.avatar_url, &policy).map_err(|err| {
            let key = match err {
                AvatarUrlError::Empty => "validation.required",
                AvatarUrlError::TooLong => "validation.too_long",
                AvatarUrlError::Malformed => "validation.url_invalid",
                AvatarUrlError::NotHttps => "validation.url_must_be_https",
                AvatarUrlError::WrongHost => "validation.invalid_image_domain",
                AvatarUrlError::WrongCloud => "validation.invalid_cloud_name",
                AvatarUrlError::WrongAssetType => "validation.invalid_asset_type",
                AvatarUrlError::WrongDeliveryType => "validation.invalid_delivery_type",
                AvatarUrlError::WrongStructure => "validation.invalid_cloudinary_structure",
                AvatarUrlError::NotOwner => "validation.invalid_owner",
                AvatarUrlError::BadExtension => "validation.invalid_file_extension",
            };

            AppError::Validation(vec![Violation {
                pointer: "/avatar_url".to_string(),
                key,
            }])
        })?;

        if self.crop_coordinates.width <= 0 || self.crop_coordinates.height <= 0 {
            return Err(AppError::Validation(vec![Violation {
                pointer: "/crop_coordinates".to_string(),
                key: "validation.invalid_crop_dimensions",
            }]));
        }

        Ok(AvatarUpload {
            user_id: user,
            asset_id: self.asset_id,
            avatar_url: avatar_url.into_string(),
            crop_coordinates: self.crop_coordinates,
        })
    }
}

#[derive(Serialize)]
pub struct SignatureResponse {
    pub signature: String,
    pub timestamp: u64,
    pub api_key: String,
    pub cloud_name: String,
    pub folder: String,
}

#[derive(Debug, Deserialize)]
pub struct FollowBarberRequest {
    pub barber_id: Uuid,
}

#[cfg(test)]
mod style_preference_tests {
    use uuid::Uuid;

    use super::{
        ClientProfileResponse, StylePreferencesResponse, UpdateStylePreferencesRequest,
    };
    use crate::domain::{
        user::value_objects::CropCoordinates,
        views::unified_user_view::{ClientProfileAvatar, ClientProfileViewSection},
    };
    use crate::application::error::AppError;
    use crate::transport::response::ApiResponse;

    #[test]
    fn profile_response_contains_only_persisted_client_fields() {
        let response = ClientProfileResponse::from(ClientProfileViewSection {
            is_initialized: true,
            avatar: Some(ClientProfileAvatar {
                asset_id: Uuid::new_v4(),
                avatar_url: Some("https://res.cloudinary.com/example/image/upload/avatar.jpg".to_string()),
                crop_cordinate: CropCoordinates {
                    x: 10,
                    y: 20,
                    width: 120,
                    height: 120,
                },
            }),
            selected_styles: vec!["fade".to_string(), "textured".to_string()],
            ..Default::default()
        });

        let value = serde_json::to_value(response).unwrap();
        let data = value.as_object().unwrap();

        assert_eq!(data.len(), 4);
        assert_eq!(value["is_initialized"], true);
        assert_eq!(
            value["avatar"]["crop_coordinates"],
            serde_json::json!({"x": 10, "y": 20, "width": 120, "height": 120})
        );
        assert_eq!(
            value["selected_styles"],
            serde_json::json!(["fade", "textured"])
        );
        assert_eq!(value["followed_barber_ids"], serde_json::json!([]));
        assert!(value.get("city").is_none());
        assert!(value.get("search_radius_km").is_none());
        assert!(value.get("onboarding_completed").is_none());
    }

    #[test]
    fn missing_photo_ids_use_the_standard_validation_error() {
        let request: UpdateStylePreferencesRequest = serde_json::from_str("{}").unwrap();
        let Err(AppError::Validation(violations)) = request.selected_photo_ids() else {
            panic!("expected a validation error");
        };

        assert_eq!(violations[0].pointer, "/selected_style_photo_ids");
        assert_eq!(violations[0].key, "validation.required");
    }

    #[test]
    fn empty_photo_selection_is_valid() {
        let request: UpdateStylePreferencesRequest =
            serde_json::from_str(r#"{"selected_style_photo_ids":[]}"#).unwrap();
        let selected = request.selected_photo_ids().unwrap();

        assert!(selected.is_empty());
    }

    #[test]
    fn response_uses_the_success_envelope_and_resolved_styles() {
        let response = ApiResponse::success(StylePreferencesResponse {
            selected_styles: vec!["curly".to_string(), "volume".to_string()],
        });
        let value = serde_json::to_value(response).unwrap();

        assert_eq!(value["success"], true);
        assert_eq!(
            value["data"]["selected_styles"],
            serde_json::json!(["curly", "volume"])
        );
        assert!(value["data"].get("selected_style_photo_ids").is_none());
    }
}
