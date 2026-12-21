use serde::{Deserialize, Serialize};

use crate::application::{
    error::{AppError, Violation},
    ports::location_resolver::{LocationSuggestion, ResolvedLocation},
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

#[derive(Debug, Deserialize)]
pub struct SearchLocationRequest {
    pub query: String,
}

impl SearchLocationRequest {
    pub fn validate(mut self) -> Result<Self, AppError> {
        let query = self.query.trim();
        let query_length = query.chars().count();

        if !(3..=100).contains(&query_length) {
            return Err(AppError::Validation(vec![Violation {
                pointer: "/query".to_string(),
                key: "validation.invalid_location_query",
            }]));
        }

        self.query = query.to_string();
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
            osm_type: location.osm_type,
            osm_id: location.osm_id,
            feature_class: location.feature_class,
            feature_type: location.feature_type,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LocationSearchSuggestionResponse {
    pub name: Option<String>,
    pub display_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub locality: Option<String>,
    pub district: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub osm_type: Option<String>,
    pub osm_id: Option<i64>,
    pub feature_class: Option<String>,
    pub feature_type: Option<String>,
}

impl From<LocationSuggestion> for LocationSearchSuggestionResponse {
    fn from(location: LocationSuggestion) -> Self {
        Self {
            name: location.name,
            display_name: location.display_name,
            latitude: location.latitude,
            longitude: location.longitude,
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
        assert!(
            ReverseLocationRequest {
                latitude: 90.0,
                longitude: -180.0,
            }
            .validate()
            .is_ok()
        );
    }

    #[test]
    fn rejects_out_of_range_latitude_and_longitude() {
        assert!(
            ReverseLocationRequest {
                latitude: 90.1,
                longitude: 0.0,
            }
            .validate()
            .is_err()
        );

        assert!(
            ReverseLocationRequest {
                latitude: 0.0,
                longitude: -180.1,
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn rejects_non_finite_coordinates() {
        assert!(
            ReverseLocationRequest {
                latitude: f64::NAN,
                longitude: 0.0,
            }
            .validate()
            .is_err()
        );

        assert!(
            ReverseLocationRequest {
                latitude: 0.0,
                longitude: f64::INFINITY,
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn trims_valid_location_search_queries() {
        let request = SearchLocationRequest {
            query: "  Algiers  ".to_string(),
        }
        .validate()
        .unwrap();

        assert_eq!(request.query, "Algiers");
    }

    #[test]
    fn rejects_location_search_queries_outside_length_bounds() {
        let too_long = "a".repeat(101);

        for query in ["", "  ", "Al", too_long.as_str()] {
            assert!(
                SearchLocationRequest {
                    query: query.to_string(),
                }
                .validate()
                .is_err()
            );
        }
    }
}
