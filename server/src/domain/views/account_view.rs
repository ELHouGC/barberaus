use chrono::{DateTime, NaiveDate, Utc};
use cqrs_es::{EventEnvelope, View};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::user::account_aggregate::{Gender, UserAccountAggregate};
use crate::domain::user::client_profile_aggregate::ClientProfileAggregate;
use crate::domain::user::events::ClientProfileEvent;
use crate::domain::user::events::UserAccountEvent;
use crate::domain::user::value_objects::CropCoordinates;

// -----------------------------------------------------------------------------
// Account View Data Structure
// -----------------------------------------------------------------------------
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct AccountView {
    pub user_id: Option<Uuid>,
    pub identity: Option<IdentityViewSection>,
    pub client_profile: Option<ClientProfileViewSection>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct IdentityViewSection {
    pub email: String,
    pub full_name: String,
    pub date_of_birth: Option<NaiveDate>,
    pub gender: Option<Gender>,
    pub is_email_verified: bool,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClientProfileViewSection {
    pub is_initialized: bool,
    pub avatar: Option<ClientProfileAvatar>,
    pub onboarding_completed: bool,
    pub city: Option<String>,
    pub search_radius_km: i32,
    pub selected_styles: Vec<String>,
    pub followed_barber_ids: Vec<Uuid>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClientProfileAvatar {
    pub asset_id: Uuid,
    pub avatar_url: Option<String>,
    pub crop_cordinate: CropCoordinates,
}

impl View<UserAccountAggregate> for AccountView {
    fn update(&mut self, event: &EventEnvelope<UserAccountAggregate>) {
        match &event.payload {
            UserAccountEvent::UserRegistered {
                user_id,
                email,
                full_name,
                registered_at,
                date_of_birth,
                gender,
                ..
            } => {
                self.user_id = Some(*user_id);
                self.identity = Some(IdentityViewSection {
                    email: email.clone(),
                    full_name: full_name.clone(),
                    date_of_birth: *date_of_birth,
                    gender: *gender,
                    is_email_verified: false,
                });
                self.updated_at = Some(*registered_at);
            }

            UserAccountEvent::EmailVerified { verified_at, .. } => {
                if let Some(identity) = &mut self.identity {
                    identity.is_email_verified = true;
                }
                self.updated_at = Some(*verified_at);
            }

            // Kept on the legacy account event stream for replay compatibility.
            // Barber capability is now queried from barber_profiles.user_id.
            UserAccountEvent::BarberProfileEnabled { .. } => {}
        }
    }
}

impl View<ClientProfileAggregate> for AccountView {
    fn update(&mut self, event: &EventEnvelope<ClientProfileAggregate>) {
        match &event.payload {
            ClientProfileEvent::ClientProfileInitialized { created_at, .. } => {
                self.client_profile = Some(ClientProfileViewSection {
                    is_initialized: true,
                    avatar: None,
                    onboarding_completed: false,
                    city: None,
                    search_radius_km: 10,
                    selected_styles: Vec::new(),
                    followed_barber_ids: Vec::new(),
                });
                self.updated_at = Some(*created_at);
            }
            ClientProfileEvent::AvatarUpdated {
                asset_id,
                avatar_url,
                crop_coordinates,
            } => {
                if let Some(profile) = &mut self.client_profile {
                    profile.avatar = Some(ClientProfileAvatar {
                        asset_id: *asset_id,
                        avatar_url: Some(avatar_url.clone()),
                        crop_cordinate: crop_coordinates.clone(),
                    });
                }
            }
            ClientProfileEvent::AvatarRemoved {
                asset_id,
                removed_at,
            } => {
                if let Some(profile) = &mut self.client_profile {
                    if profile
                        .avatar
                        .as_ref()
                        .is_some_and(|avatar| avatar.asset_id == *asset_id)
                    {
                        profile.avatar = None;
                    }
                }
                self.updated_at = Some(*removed_at);
            }
            ClientProfileEvent::StylePreferencesUpdated {
                selected_styles,
                updated_at,
            } => {
                if let Some(profile) = &mut self.client_profile {
                    for style in selected_styles {
                        if !profile.selected_styles.contains(style) {
                            profile.selected_styles.push(style.clone());
                        }
                    }
                }
                self.updated_at = Some(*updated_at);
            }
            ClientProfileEvent::BarberFollowed {
                barber_id,
                followed_at,
                ..
            } => {
                if let Some(profile) = &mut self.client_profile {
                    if !profile.followed_barber_ids.contains(barber_id) {
                        profile.followed_barber_ids.push(*barber_id);
                    }
                }
                self.updated_at = Some(*followed_at);
            }
            ClientProfileEvent::BarberUnfollowed {
                barber_id,
                unfollowed_at,
                ..
            } => {
                if let Some(profile) = &mut self.client_profile {
                    profile.followed_barber_ids.retain(|id| id != barber_id);
                }
                self.updated_at = Some(*unfollowed_at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use chrono::Utc;
    use cqrs_es::{EventEnvelope, View};
    use uuid::Uuid;

    use super::{AccountView, ClientProfileViewSection, IdentityViewSection};
    use crate::domain::user::{
        account_aggregate::UserAccountAggregate,
        client_profile_aggregate::ClientProfileAggregate,
        events::{ClientProfileEvent, UserAccountEvent},
    };

    #[test]
    fn avatar_removed_projection_clears_the_saved_avatar() {
        let asset_id = Uuid::new_v4();
        let mut view = AccountView {
            client_profile: Some(ClientProfileViewSection {
                is_initialized: true,
                avatar: Some(crate::domain::views::account_view::ClientProfileAvatar {
                    asset_id,
                    avatar_url: Some(
                        "https://res.cloudinary.com/test/image/upload/avatar.jpg".to_string(),
                    ),
                    crop_cordinate: Default::default(),
                }),
                ..Default::default()
            }),
            ..Default::default()
        };
        let removed_at = Utc::now();
        let event = EventEnvelope::<ClientProfileAggregate> {
            aggregate_id: Uuid::new_v4().to_string(),
            sequence: 2,
            payload: ClientProfileEvent::AvatarRemoved {
                asset_id,
                removed_at,
            },
            metadata: HashMap::new(),
        };

        view.update(&event);

        assert_eq!(view.client_profile.unwrap().avatar, None);
        assert_eq!(view.updated_at, Some(removed_at));
    }

    #[test]
    fn style_preference_projection_appends_event_styles_without_duplicates() {
        let mut view = AccountView {
            client_profile: Some(ClientProfileViewSection {
                selected_styles: vec!["fade".to_string()],
                ..Default::default()
            }),
            ..Default::default()
        };
        let event = EventEnvelope::<ClientProfileAggregate> {
            aggregate_id: Uuid::new_v4().to_string(),
            sequence: 1,
            payload: ClientProfileEvent::StylePreferencesUpdated {
                selected_styles: vec![
                    "curly".to_string(),
                    "curly".to_string(),
                    "fade".to_string(),
                    "volume".to_string(),
                ],
                updated_at: Utc::now(),
            },
            metadata: HashMap::new(),
        };

        view.update(&event);

        assert_eq!(
            view.client_profile.unwrap().selected_styles,
            ["fade", "curly", "volume"]
        );
    }

    #[test]
    fn barber_unfollowed_projection_removes_the_barber_id() {
        let client_id = Uuid::new_v4();
        let barber_id = Uuid::new_v4();
        let mut view = AccountView {
            client_profile: Some(ClientProfileViewSection {
                is_initialized: true,
                followed_barber_ids: vec![barber_id],
                ..Default::default()
            }),
            ..Default::default()
        };
        let unfollowed_at = Utc::now();
        let event = EventEnvelope::<ClientProfileAggregate> {
            aggregate_id: client_id.to_string(),
            sequence: 2,
            payload: ClientProfileEvent::BarberUnfollowed {
                client_id,
                barber_id,
                unfollowed_at,
            },
            metadata: HashMap::new(),
        };
        view.update(&event);
        assert!(view.client_profile.unwrap().followed_barber_ids.is_empty());
        assert_eq!(view.updated_at, Some(unfollowed_at));
    }

    #[test]
    fn client_profile_initialization_is_projected_as_profile_state() {
        let user_id = Uuid::new_v4();
        let mut view = AccountView {
            identity: Some(IdentityViewSection {
                email: "client@example.com".to_string(),
                full_name: "Client".to_string(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let event = EventEnvelope::<ClientProfileAggregate> {
            aggregate_id: user_id.to_string(),
            sequence: 1,
            payload: ClientProfileEvent::ClientProfileInitialized {
                client_id: user_id,
                created_at: Utc::now(),
            },
            metadata: HashMap::new(),
        };

        view.update(&event);

        assert!(view.client_profile.as_ref().unwrap().is_initialized);
        let payload = serde_json::to_value(view).unwrap();
        assert!(payload["identity"].get("has_client_profile").is_none());
        assert!(payload["identity"].get("has_barber_profile").is_none());
    }

    #[test]
    fn legacy_barber_capability_event_does_not_project_an_ownership_flag() {
        let user_id = Uuid::new_v4();
        let mut view = AccountView::default();
        let event = EventEnvelope::<UserAccountAggregate> {
            aggregate_id: user_id.to_string(),
            sequence: 2,
            payload: UserAccountEvent::BarberProfileEnabled {
                user_id,
                enabled_at: Utc::now(),
            },
            metadata: HashMap::new(),
        };

        view.update(&event);

        let payload = serde_json::to_value(view).unwrap();
        assert!(payload["identity"].is_null());
        assert!(payload.get("has_barber_profile").is_none());
    }
}
