use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::application::{
    error::{AppError, Violation},
    ports::barber_discovery_repository::{
        BarberWorkArrangementRecord, NearbyBarberRecord,
    },
};

#[derive(Debug, Deserialize)]
pub struct SearchBarbersRequest {
    pub latitude: f64,
    pub longitude: f64,
    pub radius_km: i32,
}

impl SearchBarbersRequest {
    pub fn validate(self) -> Result<Self, AppError> {
        if !self.latitude.is_finite() || !(-90.0..=90.0).contains(&self.latitude) {
            return Err(AppError::Validation(vec![Violation {
                pointer: "/latitude".to_string(),
                key: "validation.invalid_latitude",
            }]));
        }

        if !self.longitude.is_finite() || !(-180.0..=180.0).contains(&self.longitude) {
            return Err(AppError::Validation(vec![Violation {
                pointer: "/longitude".to_string(),
                key: "validation.invalid_longitude",
            }]));
        }

        if !matches!(self.radius_km, 3 | 5 | 10 | 25) {
            return Err(AppError::Validation(vec![Violation {
                pointer: "/radius_km".to_string(),
                key: "validation.invalid_search_radius",
            }]));
        }

        Ok(self)
    }
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BarberWorkArrangementResponse {
    ShopBranch {
        shop_id: Uuid,
        shop_name: String,
        branch_id: Uuid,
        branch_name: String,
        location_name: Option<String>,
        location_address: Option<String>,
        distance_km: f64,
    },
    MobileServiceArea {
        area_id: Uuid,
        area_name: String,
        country_code: Option<String>,
    },
}

impl From<BarberWorkArrangementRecord> for BarberWorkArrangementResponse {
    fn from(arrangement: BarberWorkArrangementRecord) -> Self {
        match arrangement {
            BarberWorkArrangementRecord::ShopBranch {
                shop_id,
                shop_name,
                branch_id,
                branch_name,
                location_name,
                location_address,
                distance_km,
            } => Self::ShopBranch {
                shop_id,
                shop_name,
                branch_id,
                branch_name,
                location_name,
                location_address,
                distance_km,
            },
            BarberWorkArrangementRecord::MobileServiceArea {
                area_id,
                area_name,
                country_code,
            } => Self::MobileServiceArea {
                area_id,
                area_name,
                country_code,
            },
        }
    }
}

#[derive(Debug, Serialize)]
pub struct NearbyBarberResponse {
    pub barber_id: Uuid,
    pub display_name: String,
    pub business_name: Option<String>,
    pub profile_image_url: Option<String>,
    pub profile_image_alt: Option<String>,
    pub specialties: Vec<String>,
    pub follower_count: i32,
    pub rating: Option<f64>,
    pub available: Option<bool>,
    /// Present only when a qualifying physical shop branch exists.
    pub location_name: Option<String>,
    pub location_address: Option<String>,
    /// Distance to the nearest qualifying physical branch; null for mobile-only results.
    pub distance_km: Option<f64>,
    pub work_arrangements: Vec<BarberWorkArrangementResponse>,
}

impl From<NearbyBarberRecord> for NearbyBarberResponse {
    fn from(barber: NearbyBarberRecord) -> Self {
        Self {
            barber_id: barber.barber_id,
            display_name: barber.display_name,
            business_name: barber.business_name,
            profile_image_url: barber.profile_image_url,
            profile_image_alt: barber.profile_image_alt,
            specialties: barber.specialties,
            follower_count: barber.follower_count,
            rating: barber.rating,
            available: barber.available,
            location_name: barber.location_name,
            location_address: barber.location_address,
            distance_km: barber.distance_km,
            work_arrangements: barber
                .work_arrangements
                .into_iter()
                .map(Into::into)
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SearchBarbersRequest;

    #[test]
    fn accepts_wgs84_coordinates_and_supported_radii() {
        for radius_km in [3, 5, 10, 25] {
            assert!(
                SearchBarbersRequest {
                    latitude: 36.75,
                    longitude: 3.05,
                    radius_km,
                }
                .validate()
                .is_ok()
            );
        }
    }

    #[test]
    fn rejects_invalid_coordinates_and_radius() {
        for request in [
            SearchBarbersRequest {
                latitude: 90.1,
                longitude: 0.0,
                radius_km: 5,
            },
            SearchBarbersRequest {
                latitude: 0.0,
                longitude: -180.1,
                radius_km: 5,
            },
            SearchBarbersRequest {
                latitude: f64::NAN,
                longitude: 0.0,
                radius_km: 5,
            },
            SearchBarbersRequest {
                latitude: 0.0,
                longitude: 0.0,
                radius_km: 4,
            },
        ] {
            assert!(request.validate().is_err());
        }
    }
}
