use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::application::{
    error::{AppError, Violation},
    ports::barber_profile_repository::{
        BarberSpecialtyRecord, OwnedBarberProfileRecord,
    },
};

#[derive(Debug, Deserialize)]
pub struct CreateBarberProfileRequest {
    pub display_name: String,
    pub specialties: Vec<String>,
}

impl CreateBarberProfileRequest {
    pub fn validate(&self) -> Result<(), AppError> {
        let mut violations = Vec::new();

        if self.display_name.trim().is_empty() {
            violations.push(Violation {
                pointer: "/display_name".to_string(),
                key: "validation.required",
            });
        }

        if self.specialties.is_empty() {
            violations.push(Violation {
                pointer: "/specialties".to_string(),
                key: "validation.required",
            });
        }

        if violations.is_empty() {
            Ok(())
        } else {
            Err(AppError::Validation(violations))
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BarberSpecialtyResponse {
    pub specialty_key: String,
    pub display_name: BTreeMap<String, String>,
}

impl From<BarberSpecialtyRecord> for BarberSpecialtyResponse {
    fn from(record: BarberSpecialtyRecord) -> Self {
        Self {
            specialty_key: record.specialty_key,
            display_name: record.display_name,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BarberProfileResponse {
    pub barber_id: Uuid,
    pub display_name: String,
    pub specialties: Vec<String>,
    pub is_listed: bool,
}

impl From<OwnedBarberProfileRecord> for BarberProfileResponse {
    fn from(record: OwnedBarberProfileRecord) -> Self {
        Self {
            barber_id: record.barber_id,
            display_name: record.display_name,
            specialties: record.specialties,
            is_listed: record.is_listed,
        }
    }
}
