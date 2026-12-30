use std::{io, sync::Arc};

use serde_json::Value;
use uuid::Uuid;

use crate::application::{
    error::{AppError, Violation},
    ports::{
        geographic_area_repository::{
            GeographicAreaRecord, GeographicAreaRepository, GeographicAreaUpsert,
            OPEN_STREET_MAP_SOURCE,
        },
        location_resolver::{LocationResolver, ResolvedMobileServiceArea},
    },
};

pub struct MobileServiceAreaCatalogService {
    resolver: Option<Arc<dyn LocationResolver>>,
    repository: Arc<dyn GeographicAreaRepository>,
}

impl MobileServiceAreaCatalogService {
    pub fn new(
        resolver: Option<Arc<dyn LocationResolver>>,
        repository: Arc<dyn GeographicAreaRepository>,
    ) -> Self {
        Self {
            resolver,
            repository,
        }
    }

    /// Resolves an explicitly selected OSM way/relation and upserts its
    /// validated administrative boundary in the shared geographic catalogue.
    /// This does not yet attach the area to a barber profile.
    pub async fn resolve_and_store(
        &self,
        osm_type: &str,
        osm_id: i64,
    ) -> Result<GeographicAreaRecord, AppError> {
        let osm_type = normalize_osm_type(osm_type).ok_or_else(invalid_area_error)?;
        if osm_id <= 0 {
            return Err(invalid_area_error());
        }

        let resolver = self.resolver.as_ref().ok_or_else(|| {
            AppError::unavailable(
                "nominatim",
                io::Error::new(
                    io::ErrorKind::NotConnected,
                    "NOMINATIM_BASE_URL is not configured",
                ),
            )
        })?;

        let resolved = resolver
            .resolve_mobile_service_area(&osm_type, osm_id)
            .await
            .map_err(|error| AppError::unavailable("nominatim", error))?
            .ok_or_else(invalid_area_error)?;

        if !matches_requested_object(&resolved, &osm_type, osm_id)
            || !is_supported_administrative_boundary(&resolved)
        {
            return Err(invalid_area_error());
        }

        if !is_valid_geojson_polygon(&resolved.geometry) {
            return Err(invalid_area_error());
        }

        let display_name = resolved.display_name.trim().to_string();
        if display_name.is_empty() {
            return Err(invalid_area_error());
        }

        let area_id = geographic_area_id_for_osm(&osm_type, osm_id);
        let input = GeographicAreaUpsert {
            area_id,
            source: OPEN_STREET_MAP_SOURCE.to_string(),
            osm_type,
            osm_id,
            display_name,
            country_code: normalized_country_code(resolved.country_code.as_deref()),
            feature_class: "boundary".to_string(),
            feature_type: "administrative".to_string(),
            admin_level: normalized_optional_text(resolved.admin_level.as_deref()),
            boundary_geojson: resolved.geometry,
        };

        self.repository
            .upsert_area(input)
            .await
            .map_err(AppError::from)?
            .ok_or_else(invalid_area_error)
    }
}

/// A deterministic catalogue key means repeated lookups of the same OSM
/// object converge on the same application area ID across retries and hosts.
pub fn geographic_area_id_for_osm(osm_type: &str, osm_id: i64) -> Uuid {
    let identity = format!(
        "barberaus:geographic-area:{OPEN_STREET_MAP_SOURCE}:{}:{osm_id}",
        osm_type.to_ascii_lowercase()
    );
    Uuid::new_v5(&Uuid::NAMESPACE_URL, identity.as_bytes())
}

fn normalize_osm_type(value: &str) -> Option<String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "way" => Some("way".to_string()),
        "relation" => Some("relation".to_string()),
        _ => None,
    }
}

fn matches_requested_object(
    resolved: &ResolvedMobileServiceArea,
    expected_type: &str,
    expected_id: i64,
) -> bool {
    resolved.osm_type.eq_ignore_ascii_case(expected_type) && resolved.osm_id == expected_id
}

fn is_supported_administrative_boundary(resolved: &ResolvedMobileServiceArea) -> bool {
    resolved.feature_class == "boundary" && resolved.feature_type == "administrative"
}

fn normalized_country_code(value: Option<&str>) -> Option<String> {
    let value = value?.trim();
    (value.len() == 2
        && value
            .chars()
            .all(|character| character.is_ascii_alphabetic()))
    .then(|| value.to_ascii_lowercase())
}

fn normalized_optional_text(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn is_valid_geojson_polygon(geometry: &Value) -> bool {
    let Some(geometry_type) = geometry.get("type").and_then(Value::as_str) else {
        return false;
    };
    if !matches!(geometry_type, "Polygon" | "MultiPolygon") {
        return false;
    }

    geometry
        .get("coordinates")
        .is_some_and(valid_coordinate_tree)
}

/// Recursively validates RFC 7946 coordinate arrays. A position must be
/// exactly [longitude, latitude] in WGS84; altitude is intentionally omitted
/// because the persisted administrative-boundary contract is two-dimensional.
fn valid_coordinate_tree(value: &Value) -> bool {
    let Some(values) = value.as_array() else {
        return false;
    };
    let Some(first) = values.first() else {
        return false;
    };

    if first.is_number() {
        if values.len() != 2 {
            return false;
        }
        let Some(longitude) = values[0].as_f64() else {
            return false;
        };
        let Some(latitude) = values[1].as_f64() else {
            return false;
        };
        longitude.is_finite()
            && latitude.is_finite()
            && (-180.0..=180.0).contains(&longitude)
            && (-90.0..=90.0).contains(&latitude)
    } else {
        values.iter().all(valid_coordinate_tree)
    }
}

fn invalid_area_error() -> AppError {
    AppError::Validation(vec![Violation {
        pointer: "/area".to_string(),
        key: "validation.unsupported_area_boundary",
    }])
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use serde_json::json;

    use super::*;
    use crate::application::ports::{
        geographic_area_repository::GeographicAreaRepository,
        location_resolver::{LocationResolverError, LocationSuggestion, ResolvedLocation},
        repo_error::RepoError,
    };

    struct FixedResolver {
        area: Option<ResolvedMobileServiceArea>,
    }

    #[async_trait]
    impl LocationResolver for FixedResolver {
        async fn reverse(
            &self,
            _latitude: f64,
            _longitude: f64,
        ) -> Result<Option<ResolvedLocation>, LocationResolverError> {
            Ok(None)
        }

        async fn search(
            &self,
            _query: &str,
            _country_code_hint: Option<&str>,
        ) -> Result<Vec<LocationSuggestion>, LocationResolverError> {
            Ok(Vec::new())
        }

        async fn resolve_mobile_service_area(
            &self,
            _osm_type: &str,
            _osm_id: i64,
        ) -> Result<Option<ResolvedMobileServiceArea>, LocationResolverError> {
            Ok(self.area.clone())
        }
    }

    #[derive(Default)]
    struct RecordingRepository {
        last_input: Mutex<Option<GeographicAreaUpsert>>,
    }

    #[async_trait]
    impl GeographicAreaRepository for RecordingRepository {
        async fn upsert_area(
            &self,
            area: GeographicAreaUpsert,
        ) -> Result<Option<GeographicAreaRecord>, RepoError> {
            *self.last_input.lock().unwrap() = Some(area.clone());
            Ok(Some(GeographicAreaRecord {
                area_id: area.area_id,
                source: area.source,
                osm_type: area.osm_type,
                osm_id: area.osm_id,
                display_name: area.display_name,
                country_code: area.country_code,
                feature_class: area.feature_class,
                feature_type: area.feature_type,
                admin_level: area.admin_level,
            }))
        }
    }

    fn resolved_area(osm_type: &str, osm_id: i64) -> ResolvedMobileServiceArea {
        ResolvedMobileServiceArea {
            osm_type: osm_type.to_string(),
            osm_id,
            display_name: "Example Municipality, Example Country".to_string(),
            country_code: Some("XY".to_string()),
            feature_class: "boundary".to_string(),
            feature_type: "administrative".to_string(),
            admin_level: Some("8".to_string()),
            geometry: json!({
                "type": "Polygon",
                "coordinates": [[
                    [-3.0, 40.0],
                    [-2.9, 40.0],
                    [-2.9, 40.1],
                    [-3.0, 40.1],
                    [-3.0, 40.0]
                ]]
            }),
        }
    }

    #[tokio::test]
    async fn stores_supported_area_with_a_stable_osm_derived_id() {
        let osm_id = 123456;
        let repository = Arc::new(RecordingRepository::default());
        let service = MobileServiceAreaCatalogService::new(
            Some(Arc::new(FixedResolver {
                area: Some(resolved_area("relation", osm_id)),
            })),
            repository.clone(),
        );

        let stored = service
            .resolve_and_store(" RELATION ", osm_id)
            .await
            .unwrap();

        assert_eq!(
            stored.area_id,
            geographic_area_id_for_osm("relation", osm_id)
        );
        assert_eq!(stored.source, OPEN_STREET_MAP_SOURCE);
        assert_eq!(stored.osm_type, "relation");
        assert_eq!(stored.osm_id, osm_id);

        let input = repository.last_input.lock().unwrap().clone().unwrap();
        assert_eq!(input.boundary_geojson["type"], "Polygon");
        assert_eq!(input.country_code.as_deref(), Some("xy"));
        assert_eq!(input.admin_level.as_deref(), Some("8"));
    }

    #[tokio::test]
    async fn rejects_nodes_and_non_positive_osm_ids_before_lookup() {
        let repository = Arc::new(RecordingRepository::default());
        let service = MobileServiceAreaCatalogService::new(
            Some(Arc::new(FixedResolver { area: None })),
            repository.clone(),
        );

        assert!(matches!(
            service.resolve_and_store("node", 123).await,
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            service.resolve_and_store("way", 0).await,
            Err(AppError::Validation(_))
        ));
        assert!(repository.last_input.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn rejects_a_resolver_result_for_a_different_osm_object() {
        let repository = Arc::new(RecordingRepository::default());
        let service = MobileServiceAreaCatalogService::new(
            Some(Arc::new(FixedResolver {
                area: Some(resolved_area("way", 999)),
            })),
            repository.clone(),
        );

        assert!(matches!(
            service.resolve_and_store("way", 100).await,
            Err(AppError::Validation(violations))
                if violations.len() == 1
                    && violations[0].key == "validation.unsupported_area_boundary"
        ));
        assert!(repository.last_input.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn reports_an_unsupported_area_when_no_boundary_can_be_resolved() {
        let repository = Arc::new(RecordingRepository::default());
        let service = MobileServiceAreaCatalogService::new(
            Some(Arc::new(FixedResolver { area: None })),
            repository.clone(),
        );

        assert!(matches!(
            service.resolve_and_store("relation", 100).await,
            Err(AppError::Validation(violations))
                if violations.len() == 1
                    && violations[0].key == "validation.unsupported_area_boundary"
        ));
        assert!(repository.last_input.lock().unwrap().is_none());
    }

    #[tokio::test]
    async fn rejects_invalid_geojson_positions_before_database_persistence() {
        let mut area = resolved_area("way", 123);
        area.geometry = json!({
            "type": "Polygon",
            "coordinates": [[[200.0, 40.0], [201.0, 40.0], [201.0, 41.0], [200.0, 40.0]]]
        });
        let repository = Arc::new(RecordingRepository::default());
        let service = MobileServiceAreaCatalogService::new(
            Some(Arc::new(FixedResolver { area: Some(area) })),
            repository.clone(),
        );

        assert!(matches!(
            service.resolve_and_store("way", 123).await,
            Err(AppError::Validation(_))
        ));
        assert!(repository.last_input.lock().unwrap().is_none());
    }

    #[test]
    fn osm_identity_maps_to_the_same_catalogue_id() {
        assert_eq!(
            geographic_area_id_for_osm("WAY", 456),
            geographic_area_id_for_osm("way", 456)
        );
        assert_ne!(
            geographic_area_id_for_osm("way", 456),
            geographic_area_id_for_osm("relation", 456)
        );
    }
}
