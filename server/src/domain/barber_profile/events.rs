use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum BarberProfileEvent {
    BarberProfileCreated {
        barber_id: Uuid,
        owner_user_id: Uuid,
        display_name: String,
        specialties: Vec<String>,
        is_listed: bool,
        created_at: DateTime<Utc>,
    },
    MobileServiceAreasSet {
        barber_id: Uuid,
        actor_user_id: Uuid,
        area_ids: Vec<Uuid>,
        updated_at: DateTime<Utc>,
    },
}

impl cqrs_es::DomainEvent for BarberProfileEvent {
    fn event_type(&self) -> String {
        match self {
            Self::BarberProfileCreated { .. } => "BarberProfileCreated",
            Self::MobileServiceAreasSet { .. } => "MobileServiceAreasSet",
        }
        .to_string()
    }

    fn event_version(&self) -> String {
        "1.0".to_string()
    }
}
