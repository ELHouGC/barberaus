use serde::{Deserialize, Serialize};

use crate::{
    application::error::{AppError, Violation},
    application::ports::location_resolver::ResolvedLocation,
};

#[derive(Debug, Deserialize)]
pub struct ReverseLocationRequest {
    pub latitude: f64,
    pub longitude: f64,
}

impl ReverseLocationRequest {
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

        Ok(self)
    }
}

#[derive(Debug, Serialize)]
pub struct ReverseLocationResponse {
    pub display_name: String,
    pub locality: Option<String>,
    pub district: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
}

impl From<ResolvedLocation> for ReverseLocationResponse {
    fn from(location: ResolvedLocation) -> Self {
        Self {
            display_name: location.display_name,
            locality: location.locality,
            district: location.district,
            region: location.region,
            country: location.country,
            country_code: location.country_code,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_coordinate_bounds() {
        assert!(ReverseLocationRequest {
            latitude: 90.0,
            longitude: -180.0,
        }
        .validate()
        .is_ok());
    }

    #[test]
    fn rejects_out_of_range_latitude_and_longitude() {
        assert!(ReverseLocationRequest {
            latitude: 90.1,
            longitude: 0.0,
        }
        .validate()
        .is_err());

        assert!(ReverseLocationRequest {
            latitude: 0.0,
            longitude: -180.1,
        }
        .validate()
        .is_err());
    }

    #[test]
    fn rejects_non_finite_coordinates() {
        assert!(ReverseLocationRequest {
            latitude: f64::NAN,
            longitude: 0.0,
        }
        .validate()
        .is_err());

        assert!(ReverseLocationRequest {
            latitude: 0.0,
            longitude: f64::INFINITY,
        }
        .validate()
        .is_err());
    }
}
