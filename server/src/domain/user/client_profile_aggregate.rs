use crate::domain::user::{events::ClientProfileEvent, value_objects::CropCoordinates};
use chrono::Utc;
use cqrs_es::{Aggregate, DomainEvent, event_sink::EventSink};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use uuid::Uuid;

use crate::domain::errors::ClientDomainError;

// -----------------------------------------------------------------------------
// Aggregate State
// -----------------------------------------------------------------------------
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ClientProfileAggregate {
    pub client_id: Option<Uuid>,
    pub is_initialized: bool,
    /// The saved asset currently selected as this profile's avatar.
    pub avatar_asset_id: Option<Uuid>,
    pub avatar_url: Option<String>,
    pub avatar_crop_coordinates: Option<CropCoordinates>,
    pub onboarding_completed: bool,
    pub city: Option<String>,
    pub search_radius_km: i32,
    pub selected_styles: Vec<String>,
    pub followed_barber_ids: Vec<Uuid>,
}

// -----------------------------------------------------------------------------
// Commands
// -----------------------------------------------------------------------------
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ClientProfileCommand {
    InitializeProfile {
        client_id: Uuid,
    },
    /// Recovery command: succeeds without appending when already initialized.
    EnsureProfileInitialized {
        client_id: Uuid,
    },
    UpdateAvatar {
        asset_id: Uuid,
        avatar_url: String,
        crop_coordinates: CropCoordinates,
    },
    RemoveAvatar,
    AppendStylePreferences {
        selected_styles: Vec<String>,
    },

    FollowBarber {
        barber_id: Uuid,
    },
    /// Removes an existing follow. Repeating the command is intentionally a no-op.
    UnfollowBarber {
        barber_id: Uuid,
    },
}

// -----------------------------------------------------------------------------
// Aggregate Logic Implementation
// -----------------------------------------------------------------------------

impl Aggregate for ClientProfileAggregate {
    type Command = ClientProfileCommand;
    type Event = ClientProfileEvent;
    type Error = ClientDomainError;
    type Services = ();
    const TYPE: &'static str = "ClientProfile";

    async fn handle(
        &mut self,
        command: Self::Command,
        _services: &Self::Services,
        sink: &EventSink<Self>,
    ) -> Result<(), Self::Error> {
        match command {
            ClientProfileCommand::InitializeProfile { client_id } => {
                if self.is_initialized {
                    return Err(ClientDomainError::AlreadyInitialized);
                }

                sink.write(
                    ClientProfileEvent::ClientProfileInitialized {
                        client_id,
                        created_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ClientProfileCommand::EnsureProfileInitialized { client_id } => {
                if !self.is_initialized {
                    sink.write(
                        ClientProfileEvent::ClientProfileInitialized {
                            client_id,
                            created_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ClientProfileCommand::UpdateAvatar {
                asset_id,
                avatar_url,
                crop_coordinates,
            } => {
                if !self.is_initialized {
                    return Err(ClientDomainError::ProfileNotInitialized);
                }
                if avatar_url.is_empty() {
                    return Err(ClientDomainError::InvalidAvatarUrl);
                }

                // A retry of the same save is idempotent. A fresh upload has a
                // fresh asset ID, even when its image bytes match an older photo.
                if self.avatar_asset_id != Some(asset_id)
                    || self.avatar_url.as_deref() != Some(avatar_url.as_str())
                    || self.avatar_crop_coordinates.as_ref() != Some(&crop_coordinates)
                {
                    sink.write(
                        ClientProfileEvent::AvatarUpdated {
                            asset_id,
                            avatar_url,
                            crop_coordinates,
                        },
                        self,
                    )
                    .await;
                }
            }
            ClientProfileCommand::RemoveAvatar => {
                if !self.is_initialized {
                    return Err(ClientDomainError::ProfileNotInitialized);
                }

                // Removing a selected photo is permanent and idempotent.
                // Replacing it never removes the previously saved asset.
                if let Some(asset_id) = self.avatar_asset_id {
                    sink.write(
                        ClientProfileEvent::AvatarRemoved {
                            asset_id,
                            removed_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
            ClientProfileCommand::AppendStylePreferences { selected_styles } => {
                if !self.is_initialized {
                    return Err(ClientDomainError::ProfileNotInitialized);
                }

                let mut known_styles: HashSet<String> =
                    self.selected_styles.iter().cloned().collect();
                let new_styles: Vec<String> = selected_styles
                    .into_iter()
                    .filter(|style| known_styles.insert(style.clone()))
                    .collect();

                if !new_styles.is_empty() {
                    sink.write(
                        ClientProfileEvent::StylePreferencesUpdated {
                            selected_styles: new_styles,
                            updated_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }

            ClientProfileCommand::FollowBarber { barber_id } => {
                if !self.is_initialized {
                    return Err(ClientDomainError::ProfileNotInitialized);
                }

                let client_id = self.client_id.ok_or(ClientDomainError::InvalidState)?;

                if client_id == barber_id {
                    return Err(ClientDomainError::CannotFollowSelf);
                }
                if self.followed_barber_ids.contains(&barber_id) {
                    return Err(ClientDomainError::AlreadyFollowing);
                }

                sink.write(
                    ClientProfileEvent::BarberFollowed {
                        client_id,
                        barber_id,
                        followed_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            ClientProfileCommand::UnfollowBarber { barber_id } => {
                if !self.is_initialized {
                    return Err(ClientDomainError::ProfileNotInitialized);
                }
                let client_id = self.client_id.ok_or(ClientDomainError::InvalidState)?;

                // DELETE semantics are retry-safe: once absent, the desired state already holds.
                if self.followed_barber_ids.contains(&barber_id) {
                    sink.write(
                        ClientProfileEvent::BarberUnfollowed {
                            client_id,
                            barber_id,
                            unfollowed_at: Utc::now(),
                        },
                        self,
                    )
                    .await;
                }
            }
        }

        Ok(())
    }

    fn apply(&mut self, event: Self::Event) {
        match event {
            ClientProfileEvent::ClientProfileInitialized { client_id, .. } => {
                self.client_id = Some(client_id);
                self.is_initialized = true;
            }
            ClientProfileEvent::AvatarUpdated {
                asset_id,
                avatar_url,
                crop_coordinates,
            } => {
                self.avatar_asset_id = Some(asset_id);
                self.avatar_url = Some(avatar_url);
                self.avatar_crop_coordinates = Some(crop_coordinates);
            }
            ClientProfileEvent::AvatarRemoved { asset_id, .. } => {
                if self.avatar_asset_id == Some(asset_id) {
                    self.avatar_asset_id = None;
                    self.avatar_url = None;
                    self.avatar_crop_coordinates = None;
                }
            }
            ClientProfileEvent::StylePreferencesUpdated {
                selected_styles, ..
            } => {
                self.selected_styles.extend(selected_styles);
            }

            ClientProfileEvent::BarberFollowed { barber_id, .. } => {
                if !self.followed_barber_ids.contains(&barber_id) {
                    self.followed_barber_ids.push(barber_id);
                }
            }
            ClientProfileEvent::BarberUnfollowed { barber_id, .. } => {
                self.followed_barber_ids
                    .retain(|followed_id| *followed_id != barber_id);
            }
        }
    }
}

// -----------------------------------------------------------------------------
// DomainEvent Implementation
// -----------------------------------------------------------------------------
impl DomainEvent for ClientProfileEvent {
    fn event_type(&self) -> String {
        match self {
            ClientProfileEvent::ClientProfileInitialized { .. } => {
                "ClientProfileInitialized".to_string()
            }
            ClientProfileEvent::AvatarUpdated { .. } => "AvatarUpdated".to_string(),
            ClientProfileEvent::AvatarRemoved { .. } => "AvatarRemoved".to_string(),
            ClientProfileEvent::StylePreferencesUpdated { .. } => {
                "StylePreferencesUpdated".to_string()
            }
            ClientProfileEvent::BarberFollowed { .. } => "BarberFollowed".to_string(),
            ClientProfileEvent::BarberUnfollowed { .. } => "BarberUnfollowed".to_string(),
        }
    }

    fn event_version(&self) -> String {
        match self {
            ClientProfileEvent::ClientProfileInitialized { .. } => "1.0".to_string(),
            ClientProfileEvent::AvatarUpdated { .. } => "1.0".to_string(),
            ClientProfileEvent::AvatarRemoved { .. } => "1.0".to_string(),
            ClientProfileEvent::StylePreferencesUpdated { .. } => "1.0".to_string(),
            ClientProfileEvent::BarberFollowed { .. } => "1.0".to_string(),
            ClientProfileEvent::BarberUnfollowed { .. } => "1.0".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use cqrs_es::{
        Aggregate, CqrsFramework, EventStore, event_sink::EventSink, mem_store::MemStore,
    };
    use uuid::Uuid;

    use super::{ClientProfileAggregate, ClientProfileCommand};
    use crate::domain::user::events::ClientProfileEvent;

    #[tokio::test]
    async fn ensure_profile_initialized_is_idempotent() {
        let client_id = Uuid::new_v4();
        let aggregate_id = client_id.to_string();
        let store = MemStore::<ClientProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::EnsureProfileInitialized { client_id },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::EnsureProfileInitialized { client_id },
        )
        .await
        .unwrap();

        let events = store.load_events(&aggregate_id).await.unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0].payload,
            ClientProfileEvent::ClientProfileInitialized { client_id: found, .. }
                if *found == client_id
        ));
    }

    #[tokio::test]
    async fn avatar_replacement_preserves_previous_asset_and_removal_is_idempotent() {
        let client_id = Uuid::new_v4();
        let aggregate_id = client_id.to_string();
        let store = MemStore::<ClientProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::InitializeProfile { client_id },
        )
        .await
        .unwrap();

        let first_asset_id = Uuid::new_v4();
        let replacement_asset_id = Uuid::new_v4();
        let first_avatar =
            "https://res.cloudinary.com/test/image/upload/v1/avatars/owner/first.jpg".to_string();
        let replacement_avatar =
            "https://res.cloudinary.com/test/image/upload/v1/avatars/owner/replacement.jpg"
                .to_string();
        let crop_coordinates = crate::domain::user::value_objects::CropCoordinates {
            x: 0,
            y: 0,
            width: 100,
            height: 100,
        };

        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::UpdateAvatar {
                asset_id: first_asset_id,
                avatar_url: first_avatar.clone(),
                crop_coordinates: crop_coordinates.clone(),
            },
        )
        .await
        .unwrap();

        // Repeating the same write after an uncertain response does not add
        // another event or create another asset instance.
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::UpdateAvatar {
                asset_id: first_asset_id,
                avatar_url: first_avatar.clone(),
                crop_coordinates: crop_coordinates.clone(),
            },
        )
        .await
        .unwrap();

        // A new upload gets a new asset ID. The first asset remains saved;
        // only the selected pointer changes.
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::UpdateAvatar {
                asset_id: replacement_asset_id,
                avatar_url: replacement_avatar.clone(),
                crop_coordinates: crop_coordinates.clone(),
            },
        )
        .await
        .unwrap();

        cqrs.execute(&aggregate_id, ClientProfileCommand::RemoveAvatar)
            .await
            .unwrap();
        cqrs.execute(&aggregate_id, ClientProfileCommand::RemoveAvatar)
            .await
            .unwrap();

        let events = store.load_events(&aggregate_id).await.unwrap();
        assert_eq!(events.len(), 4);
        assert!(matches!(
            &events[1].payload,
            ClientProfileEvent::AvatarUpdated { asset_id, .. }
                if *asset_id == first_asset_id
        ));
        assert!(matches!(
            &events[2].payload,
            ClientProfileEvent::AvatarUpdated { asset_id, .. }
                if *asset_id == replacement_asset_id
        ));
        assert!(matches!(
            &events[3].payload,
            ClientProfileEvent::AvatarRemoved { asset_id, .. }
                if *asset_id == replacement_asset_id
        ));

        let aggregate = store.load_aggregate(&aggregate_id).await.unwrap();
        assert_eq!(aggregate.aggregate.avatar_asset_id, None);
        assert_eq!(aggregate.aggregate.avatar_url, None);
        // The event stream still contains the first upload and no replacement
        // event contains an instruction to delete it.
        assert!(matches!(
            &events[2].payload,
            ClientProfileEvent::AvatarUpdated { avatar_url, .. }
                if avatar_url == &replacement_avatar
        ));
        assert!(matches!(
            &events[1].payload,
            ClientProfileEvent::AvatarUpdated { avatar_url, .. }
                if avatar_url == &first_avatar
        ));
    }

    #[tokio::test]
    async fn style_preference_command_appends_unique_resolved_styles() {
        let client_id = Uuid::new_v4();
        let mut aggregate = ClientProfileAggregate {
            client_id: Some(client_id),
            is_initialized: true,
            selected_styles: vec!["fade".to_string()],
            ..Default::default()
        };
        let sink = EventSink::<ClientProfileAggregate>::default();

        aggregate
            .handle(
                ClientProfileCommand::AppendStylePreferences {
                    selected_styles: vec![
                        "curly".to_string(),
                        "curly".to_string(),
                        "fade".to_string(),
                        "textured".to_string(),
                    ],
                },
                &(),
                &sink,
            )
            .await
            .unwrap();

        let events = sink.collect().await;
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0],
            ClientProfileEvent::StylePreferencesUpdated { selected_styles, .. }
                if selected_styles == &["curly".to_string(), "textured".to_string()]
        ));
        assert_eq!(aggregate.selected_styles, ["fade", "curly", "textured"]);

        let event_json = serde_json::to_string(&events[0]).unwrap();
        assert!(!event_json.contains("gents-curly-top"));
        assert!(!event_json.contains("gents-textured-fade"));
    }

    #[test]
    fn replaying_style_preference_events_restores_the_same_state() {
        let client_id = Uuid::new_v4();
        let mut aggregate = ClientProfileAggregate::default();
        Aggregate::apply(
            &mut aggregate,
            ClientProfileEvent::ClientProfileInitialized {
                client_id,
                created_at: Utc::now(),
            },
        );
        Aggregate::apply(
            &mut aggregate,
            ClientProfileEvent::StylePreferencesUpdated {
                selected_styles: vec!["curly".to_string(), "volume".to_string()],
                updated_at: Utc::now(),
            },
        );

        assert_eq!(
            aggregate.selected_styles,
            ["curly".to_string(), "volume".to_string()]
        );
    }

    #[tokio::test]
    async fn style_preferences_require_an_initialized_profile() {
        let mut aggregate = ClientProfileAggregate::default();
        let sink = EventSink::<ClientProfileAggregate>::default();

        let result = aggregate
            .handle(
                ClientProfileCommand::AppendStylePreferences {
                    selected_styles: vec!["fade".to_string()],
                },
                &(),
                &sink,
            )
            .await;

        assert!(matches!(
            result,
            Err(crate::domain::errors::ClientDomainError::ProfileNotInitialized)
        ));
        assert!(sink.collect().await.is_empty());
    }

    #[tokio::test]
    async fn cqrs_persists_style_deltas_and_replays_appended_state() {
        let client_id = Uuid::new_v4();
        let aggregate_id = client_id.to_string();
        let store = MemStore::<ClientProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::InitializeProfile { client_id },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::AppendStylePreferences {
                selected_styles: vec!["fade".to_string(), "textured".to_string()],
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::AppendStylePreferences {
                selected_styles: vec!["curly".to_string(), "fade".to_string()],
            },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::AppendStylePreferences {
                selected_styles: Vec::new(),
            },
        )
        .await
        .unwrap();

        let events = store.load_events(&aggregate_id).await.unwrap();
        assert_eq!(events.len(), 3);
        let style_events: Vec<_> = events
            .iter()
            .filter_map(|envelope| match &envelope.payload {
                ClientProfileEvent::StylePreferencesUpdated {
                    selected_styles, ..
                } => Some(selected_styles),
                _ => None,
            })
            .collect();
        assert_eq!(style_events.len(), 2);
        assert_eq!(
            style_events[0],
            &vec!["fade".to_string(), "textured".to_string()]
        );
        assert_eq!(style_events[1], &vec!["curly".to_string()]);

        let replayed = store.load_aggregate(&aggregate_id).await.unwrap();
        assert_eq!(
            replayed.aggregate.selected_styles,
            ["fade", "textured", "curly"]
        );
    }

    #[tokio::test]
    async fn unfollow_is_persisted_and_retries_are_idempotent() {
        let client_id = Uuid::new_v4();
        let barber_id = Uuid::new_v4();
        let aggregate_id = client_id.to_string();
        let store = MemStore::<ClientProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::InitializeProfile { client_id },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::FollowBarber { barber_id },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::UnfollowBarber { barber_id },
        )
        .await
        .unwrap();
        cqrs.execute(
            &aggregate_id,
            ClientProfileCommand::UnfollowBarber { barber_id },
        )
        .await
        .unwrap();

        let events = store.load_events(&aggregate_id).await.unwrap();
        assert_eq!(events.len(), 3);
        assert!(matches!(
            &events[2].payload,
            ClientProfileEvent::BarberUnfollowed {
                client_id: event_client_id,
                barber_id: event_barber_id,
                ..
            } if *event_client_id == client_id && *event_barber_id == barber_id
        ));
        let aggregate = store.load_aggregate(&aggregate_id).await.unwrap();
        assert!(aggregate.aggregate.followed_barber_ids.is_empty());
    }
}
