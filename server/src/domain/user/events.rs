use chrono::{DateTime, NaiveDate, Utc};
use cqrs_es::DomainEvent;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::user::{account_aggregate::Gender, value_objects::CropCoordinates};
// -----------------------------------------------------------------------------
// User Events
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum UserAccountEvent {
    UserRegistered {
        user_id: Uuid,
        email: String,
        full_name: String,
        #[serde(default)]
        date_of_birth: Option<NaiveDate>,
        #[serde(default)]
        gender: Option<Gender>,
        #[serde(default = "default_registered_at")]
        registered_at: DateTime<Utc>,
    },
    EmailVerified {
        user_id: Uuid,
        verified_at: DateTime<Utc>,
    },
    ClientProfileEnabled {
        user_id: Uuid,
        enabled_at: DateTime<Utc>,
    },
    BarberProfileEnabled {
        user_id: Uuid,
        enabled_at: DateTime<Utc>,
    },
}

impl DomainEvent for UserAccountEvent {
    fn event_type(&self) -> String {
        match self {
            UserAccountEvent::UserRegistered { .. } => "UserRegistered".to_string(),
            UserAccountEvent::EmailVerified { .. } => "EmailVerified".to_string(),
            UserAccountEvent::ClientProfileEnabled { .. } => "ClientProfileEnabled".to_string(),
            UserAccountEvent::BarberProfileEnabled { .. } => "BarberProfileEnabled".to_string(),
        }
    }

    fn event_version(&self) -> String {
        match self {
            UserAccountEvent::UserRegistered { .. } => "1.0".to_string(),
            UserAccountEvent::EmailVerified { .. } => "1.0".to_string(),
            UserAccountEvent::ClientProfileEnabled { .. } => "1.0".to_string(),
            UserAccountEvent::BarberProfileEnabled { .. } => "1.0".to_string(),
        }
    }
}

// -----------------------------------------------------------------------------
// Client Events
// -----------------------------------------------------------------------------
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ClientProfileEvent {
    ClientProfileInitialized {
        client_id: Uuid,
        created_at: DateTime<Utc>,
    },
    /// Add or select a saved photo as the profile avatar, or update its crop.
    /// A different asset ID represents a different saved photo instance.
    AvatarUpdated {
        asset_id: Uuid,
        avatar_url: String,
        crop_coordinates: CropCoordinates,
    },
    /// Permanently delete the currently selected saved photo.
    AvatarRemoved {
        asset_id: Uuid,
        removed_at: DateTime<Utc>,
    },
    StylePreferencesUpdated {
        selected_styles: Vec<String>,
        updated_at: DateTime<Utc>,
    },
    BarberFollowed {
        client_id: Uuid,
        barber_id: Uuid,
        followed_at: DateTime<Utc>,
    },
    BarberUnfollowed {
        client_id: Uuid,
        barber_id: Uuid,
        unfollowed_at: DateTime<Utc>,
    },
}

fn default_registered_at() -> DateTime<Utc> {
    DateTime::from_timestamp(0, 0).unwrap_or_else(Utc::now)
}


#[cfg(test)]
mod avatar_event_tests {
    use chrono::Utc;
    use uuid::Uuid;

    use super::ClientProfileEvent;

    #[test]
    fn avatar_updated_serializes_asset_identity_and_selection_metadata() {
        let asset_id = Uuid::new_v4();
        let event = ClientProfileEvent::AvatarUpdated {
            asset_id,
            avatar_url: "https://res.cloudinary.com/demo/image/upload/avatars/user/new.jpg".to_string(),
            crop_coordinates: crate::domain::user::value_objects::CropCoordinates {
                x: 0,
                y: 0,
                width: 100,
                height: 100,
            },
        };

        let payload = serde_json::to_value(event).unwrap();
        assert_eq!(
            payload["AvatarUpdated"]["asset_id"],
            asset_id.to_string()
        );
        assert!(payload["AvatarUpdated"].get("previous_avatar_url").is_none());
    }

    #[test]
    fn avatar_removed_serializes_the_exact_asset_id_for_cleanup_trigger() {
        let asset_id = Uuid::new_v4();
        let event = ClientProfileEvent::AvatarRemoved {
            asset_id,
            removed_at: Utc::now(),
        };

        let payload = serde_json::to_value(event).unwrap();
        assert_eq!(
            payload["AvatarRemoved"]["asset_id"],
            asset_id.to_string()
        );
    }
}
