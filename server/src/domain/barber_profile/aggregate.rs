use std::collections::HashSet;

use chrono::Utc;
use cqrs_es::{Aggregate, event_sink::EventSink};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::errors::BarberDomainError;

use super::events::BarberProfileEvent;

/// A barber profile is an account-owned domain entity with its own stable ID.
/// The UUIDv5 identity makes concurrent/retried onboarding for one account
/// address the same event stream instead of creating competing profile streams.
pub fn barber_profile_id_for_user(user_id: Uuid) -> Uuid {
    let name = format!("barberaus:barber-profile:{user_id}");
    Uuid::new_v5(&Uuid::NAMESPACE_URL, name.as_bytes())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BarberProfileCommand {
    CreateProfile {
        barber_id: Uuid,
        owner_user_id: Uuid,
        display_name: String,
        specialties: Vec<String>,
    },
    /// Replaces the barber-owned set of localities covered by mobile/home visits.
    /// An empty set explicitly disables the mobile offer.
    SetMobileServiceAreas {
        area_ids: Vec<Uuid>,
    },
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct BarberProfileAggregate {
    pub barber_id: Option<Uuid>,
    pub owner_user_id: Option<Uuid>,
    pub display_name: Option<String>,
    pub specialties: Vec<String>,
    pub is_listed: bool,
    pub mobile_service_area_ids: Vec<Uuid>,
    pub created_at: Option<chrono::DateTime<Utc>>,
    pub updated_at: Option<chrono::DateTime<Utc>>,
}

impl Aggregate for BarberProfileAggregate {
    type Command = BarberProfileCommand;
    type Event = BarberProfileEvent;
    type Error = BarberDomainError;
    type Services = ();

    const TYPE: &'static str = "BarberProfile";

    async fn handle(
        &mut self,
        command: Self::Command,
        _services: &Self::Services,
        sink: &EventSink<Self>,
    ) -> Result<(), Self::Error> {
        match command {
            BarberProfileCommand::CreateProfile {
                barber_id,
                owner_user_id,
                display_name,
                specialties,
            } => {
                if self.barber_id.is_some() {
                    return Err(BarberDomainError::AlreadyInitialized);
                }

                if barber_id.is_nil() || owner_user_id.is_nil() {
                    return Err(BarberDomainError::InvalidState);
                }

                let display_name = display_name.trim().to_string();
                if display_name.is_empty() {
                    return Err(BarberDomainError::InvalidDisplayName);
                }

                if specialties.is_empty() {
                    return Err(BarberDomainError::InvalidSpecialties);
                }

                let mut seen = HashSet::with_capacity(specialties.len());
                if specialties.iter().any(|specialty| {
                    specialty.trim().is_empty() || !seen.insert(specialty.as_str())
                }) {
                    return Err(BarberDomainError::InvalidSpecialties);
                }

                sink.write(
                    BarberProfileEvent::BarberProfileCreated {
                        barber_id,
                        owner_user_id,
                        display_name,
                        specialties,
                        // The onboarding create action is the explicit publish
                        // decision from the existing product flow.
                        is_listed: true,
                        created_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
            BarberProfileCommand::SetMobileServiceAreas { mut area_ids } => {
                let (Some(barber_id), Some(actor_user_id)) = (self.barber_id, self.owner_user_id)
                else {
                    return Err(BarberDomainError::ProfileNotInitialized);
                };

                let mut seen = HashSet::with_capacity(area_ids.len());
                if area_ids
                    .iter()
                    .any(|area_id| area_id.is_nil() || !seen.insert(*area_id))
                {
                    return Err(BarberDomainError::InvalidMobileServiceAreas);
                }

                // The selected-area collection is a set. A canonical order
                // makes retries and comparisons independent of client order.
                area_ids.sort_unstable();
                if area_ids == self.mobile_service_area_ids {
                    return Ok(());
                }

                sink.write(
                    BarberProfileEvent::MobileServiceAreasSet {
                        barber_id,
                        actor_user_id,
                        area_ids,
                        updated_at: Utc::now(),
                    },
                    self,
                )
                .await;
            }
        }

        Ok(())
    }

    fn apply(&mut self, event: Self::Event) {
        match event {
            BarberProfileEvent::BarberProfileCreated {
                barber_id,
                owner_user_id,
                display_name,
                specialties,
                is_listed,
                created_at,
            } => {
                self.barber_id = Some(barber_id);
                self.owner_user_id = Some(owner_user_id);
                self.display_name = Some(display_name);
                self.specialties = specialties;
                self.is_listed = is_listed;
                self.created_at = Some(created_at);
                self.updated_at = Some(created_at);
            }
            BarberProfileEvent::MobileServiceAreasSet {
                area_ids,
                updated_at,
                ..
            } => {
                self.mobile_service_area_ids = area_ids;
                self.updated_at = Some(updated_at);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use cqrs_es::{CqrsFramework, EventStore, mem_store::MemStore};
    use uuid::Uuid;

    use super::{BarberProfileAggregate, BarberProfileCommand, barber_profile_id_for_user};
    use crate::domain::{barber_profile::events::BarberProfileEvent, errors::BarberDomainError};

    #[tokio::test]
    async fn onboarding_creates_one_profile_event_and_rebuilds_aggregate_state() {
        let owner_user_id = Uuid::new_v4();
        let barber_id = barber_profile_id_for_user(owner_user_id);
        let store = MemStore::<BarberProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());

        cqrs.execute(
            &barber_id.to_string(),
            BarberProfileCommand::CreateProfile {
                barber_id,
                owner_user_id,
                display_name: "  Barber Name  ".to_string(),
                specialties: vec!["fades_and_tapers".to_string(), "beard_grooming".to_string()],
            },
        )
        .await
        .unwrap();

        let events = store.load_events(&barber_id.to_string()).await.unwrap();
        assert_eq!(events.len(), 1);
        assert!(matches!(
            &events[0].payload,
            BarberProfileEvent::BarberProfileCreated {
                barber_id: event_barber_id,
                owner_user_id: event_owner_id,
                display_name,
                is_listed: true,
                ..
            } if *event_barber_id == barber_id
                && *event_owner_id == owner_user_id
                && display_name == "Barber Name"
        ));

        let aggregate = store.load_aggregate(&barber_id.to_string()).await.unwrap();
        assert_eq!(aggregate.aggregate.barber_id, Some(barber_id));
        assert_eq!(aggregate.aggregate.owner_user_id, Some(owner_user_id));
        assert_eq!(
            aggregate.aggregate.display_name.as_deref(),
            Some("Barber Name")
        );
        assert_eq!(aggregate.aggregate.specialties.len(), 2);
        assert!(aggregate.aggregate.is_listed);
    }

    #[tokio::test]
    async fn onboarding_cannot_create_a_second_profile_in_the_same_stream() {
        let owner_user_id = Uuid::new_v4();
        let barber_id = barber_profile_id_for_user(owner_user_id);
        let store = MemStore::<BarberProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store, Vec::new(), ());
        let command = || BarberProfileCommand::CreateProfile {
            barber_id,
            owner_user_id,
            display_name: "Barber Name".to_string(),
            specialties: vec!["haircutting".to_string()],
        };

        cqrs.execute(&barber_id.to_string(), command())
            .await
            .unwrap();
        let error = cqrs
            .execute(&barber_id.to_string(), command())
            .await
            .unwrap_err();

        assert!(matches!(
            error,
            cqrs_es::AggregateError::UserError(BarberDomainError::AlreadyInitialized)
        ));
    }

    #[test]
    fn profile_identity_is_stable_for_the_same_account_and_distinct_between_accounts() {
        let first_user = Uuid::new_v4();
        let second_user = Uuid::new_v4();

        assert_eq!(
            barber_profile_id_for_user(first_user),
            barber_profile_id_for_user(first_user)
        );
        assert_ne!(
            barber_profile_id_for_user(first_user),
            barber_profile_id_for_user(second_user)
        );
    }

    #[tokio::test]
    async fn mobile_service_areas_are_canonical_idempotent_and_clearable() {
        let owner_user_id = Uuid::new_v4();
        let barber_id = barber_profile_id_for_user(owner_user_id);
        let store = MemStore::<BarberProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        cqrs.execute(
            &barber_id.to_string(),
            BarberProfileCommand::CreateProfile {
                barber_id,
                owner_user_id,
                display_name: "Barber Name".to_string(),
                specialties: vec!["haircutting".to_string()],
            },
        )
        .await
        .unwrap();

        let first_area = Uuid::new_v4();
        let second_area = Uuid::new_v4();
        let mut expected = vec![first_area, second_area];
        expected.sort_unstable();

        cqrs.execute(
            &barber_id.to_string(),
            BarberProfileCommand::SetMobileServiceAreas {
                area_ids: vec![second_area, first_area],
            },
        )
        .await
        .unwrap();
        // Reordering the same set is a no-op and must not append another event.
        cqrs.execute(
            &barber_id.to_string(),
            BarberProfileCommand::SetMobileServiceAreas {
                area_ids: vec![first_area, second_area],
            },
        )
        .await
        .unwrap();

        let events = store.load_events(&barber_id.to_string()).await.unwrap();
        assert_eq!(events.len(), 2);
        let aggregate = store.load_aggregate(&barber_id.to_string()).await.unwrap();
        assert_eq!(aggregate.aggregate.mobile_service_area_ids, expected);

        // An empty selection is an explicit, replayable disable operation.
        cqrs.execute(
            &barber_id.to_string(),
            BarberProfileCommand::SetMobileServiceAreas { area_ids: vec![] },
        )
        .await
        .unwrap();
        let events = store.load_events(&barber_id.to_string()).await.unwrap();
        assert_eq!(events.len(), 3);
        let aggregate = store.load_aggregate(&barber_id.to_string()).await.unwrap();
        assert!(aggregate.aggregate.mobile_service_area_ids.is_empty());
    }

    #[tokio::test]
    async fn mobile_service_area_command_rejects_duplicate_and_nil_ids() {
        let owner_user_id = Uuid::new_v4();
        let barber_id = barber_profile_id_for_user(owner_user_id);
        let store = MemStore::<BarberProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store.clone(), Vec::new(), ());
        cqrs.execute(
            &barber_id.to_string(),
            BarberProfileCommand::CreateProfile {
                barber_id,
                owner_user_id,
                display_name: "Barber Name".to_string(),
                specialties: vec!["haircutting".to_string()],
            },
        )
        .await
        .unwrap();

        let duplicate = Uuid::new_v4();
        let duplicate_result = cqrs
            .execute(
                &barber_id.to_string(),
                BarberProfileCommand::SetMobileServiceAreas {
                    area_ids: vec![duplicate, duplicate],
                },
            )
            .await;
        assert!(matches!(
            duplicate_result,
            Err(cqrs_es::AggregateError::UserError(
                BarberDomainError::InvalidMobileServiceAreas
            ))
        ));

        let nil_result = cqrs
            .execute(
                &barber_id.to_string(),
                BarberProfileCommand::SetMobileServiceAreas {
                    area_ids: vec![Uuid::nil()],
                },
            )
            .await;
        assert!(matches!(
            nil_result,
            Err(cqrs_es::AggregateError::UserError(
                BarberDomainError::InvalidMobileServiceAreas
            ))
        ));

        let events = store.load_events(&barber_id.to_string()).await.unwrap();
        assert_eq!(events.len(), 1);
    }

    #[tokio::test]
    async fn mobile_service_areas_cannot_be_set_before_profile_creation() {
        let barber_id = Uuid::new_v4();
        let store = MemStore::<BarberProfileAggregate>::default();
        let cqrs = CqrsFramework::new(store, Vec::new(), ());
        let result = cqrs
            .execute(
                &barber_id.to_string(),
                BarberProfileCommand::SetMobileServiceAreas {
                    area_ids: vec![Uuid::new_v4()],
                },
            )
            .await;
        assert!(matches!(
            result,
            Err(cqrs_es::AggregateError::UserError(
                BarberDomainError::ProfileNotInitialized
            ))
        ));
    }

}
