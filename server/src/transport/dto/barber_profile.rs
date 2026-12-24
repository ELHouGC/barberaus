use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::application::{
    error::{AppError, Violation},
    ports::barber_profile_repository::{
        BarberSpecialtyRecord, OwnedBarberProfileRecord, OwnedMobileServiceAreaRecord,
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

#[derive(Debug, Deserialize)]
pub struct SetMobileServiceAreasRequest {
    /// Complete replacement set. An empty array explicitly disables mobile service.
    pub areas: Vec<MobileServiceAreaSelectionRequest>,
}

#[derive(Debug, Deserialize)]
pub struct MobileServiceAreaSelectionRequest {
    pub osm_type: String,
    pub osm_id: i64,
}

impl SetMobileServiceAreasRequest {
    pub fn validate(self) -> Result<Vec<(String, i64)>, AppError> {
        let mut violations = Vec::new();
        let mut seen = HashSet::with_capacity(self.areas.len());
        let mut selected = Vec::with_capacity(self.areas.len());

        for (index, area) in self.areas.into_iter().enumerate() {
            let osm_type = area.osm_type.trim().to_ascii_lowercase();
            if !matches!(osm_type.as_str(), "way" | "relation") {
                violations.push(Violation {
                    pointer: format!("/areas/{index}/osm_type"),
                    key: "validation.invalid_osm_type",
                });
                continue;
            }

            if area.osm_id <= 0 {
                violations.push(Violation {
                    pointer: format!("/areas/{index}/osm_id"),
                    key: "validation.invalid_osm_id",
                });
                continue;
            }

            if !seen.insert((osm_type.clone(), area.osm_id)) {
                violations.push(Violation {
                    pointer: format!("/areas/{index}"),
                    key: "validation.duplicate",
                });
                continue;
            }

            selected.push((osm_type, area.osm_id));
        }

        if violations.is_empty() {
            Ok(selected)
        } else {
            Err(AppError::Validation(violations))
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BarberMobileServiceAreaResponse {
    pub area_id: Uuid,
    pub source: String,
    pub osm_type: String,
    pub osm_id: i64,
    pub display_name: String,
    pub country_code: Option<String>,
    pub feature_class: String,
    pub feature_type: String,
    pub admin_level: Option<String>,
}

impl From<OwnedMobileServiceAreaRecord> for BarberMobileServiceAreaResponse {
    fn from(record: OwnedMobileServiceAreaRecord) -> Self {
        Self {
            area_id: record.area_id,
            source: record.source,
            osm_type: record.osm_type,
            osm_id: record.osm_id,
            display_name: record.display_name,
            country_code: record.country_code,
            feature_class: record.feature_class,
            feature_type: record.feature_type,
            admin_level: record.admin_level,
        }
    }
}

#[cfg(test)]
mod mobile_service_area_request_tests {
    use super::*;

    #[test]
    fn empty_selection_is_valid_and_means_clear() {
        let selected = SetMobileServiceAreasRequest { areas: vec![] }
            .validate()
            .expect("an empty replacement set is valid");
        assert!(selected.is_empty());
    }

    #[test]
    fn normalizes_osm_types_and_rejects_duplicate_identities() {
        let result = SetMobileServiceAreasRequest {
            areas: vec![
                MobileServiceAreaSelectionRequest {
                    osm_type: " Relation ".to_string(),
                    osm_id: 42,
                },
                MobileServiceAreaSelectionRequest {
                    osm_type: "relation".to_string(),
                    osm_id: 42,
                },
            ],
        }
        .validate();

        let Err(AppError::Validation(violations)) = result else {
            panic!("expected duplicate OSM identity validation error");
        };
        assert_eq!(violations.len(), 1);
        assert_eq!(violations[0].pointer, "/areas/1");
        assert_eq!(violations[0].key, "validation.duplicate");
    }

    #[test]
    fn rejects_nodes_and_non_positive_osm_ids() {
        let result = SetMobileServiceAreasRequest {
            areas: vec![
                MobileServiceAreaSelectionRequest {
                    osm_type: "node".to_string(),
                    osm_id: 42,
                },
                MobileServiceAreaSelectionRequest {
                    osm_type: "way".to_string(),
                    osm_id: 0,
                },
            ],
        }
        .validate();

        let Err(AppError::Validation(violations)) = result else {
            panic!("expected OSM identity validation errors");
        };
        assert_eq!(violations.len(), 2);
        assert_eq!(violations[0].key, "validation.invalid_osm_type");
        assert_eq!(violations[1].key, "validation.invalid_osm_id");
    }
}
