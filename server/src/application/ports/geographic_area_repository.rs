use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use super::repo_error::RepoError;

pub const OPEN_STREET_MAP_SOURCE: &str = "openstreetmap";

#[derive(Debug, Clone, PartialEq)]
pub struct GeographicAreaUpsert {
    pub area_id: Uuid,
    pub source: String,
    pub osm_type: String,
    pub osm_id: i64,
    pub display_name: String,
    pub country_code: Option<String>,
    pub feature_class: String,
    pub feature_type: String,
    pub admin_level: Option<String>,
    pub boundary_geojson: Value,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeographicAreaRecord {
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

/// Persists shared administrative boundaries after the application service
/// has resolved and checked the selected OSM object. PostGIS remains the final
/// authority for topology, geometry type, dimensionality and WGS84 bounds.
#[async_trait]
pub trait GeographicAreaRepository: Send + Sync {
    /// Returns None when PostGIS rejects the candidate geometry.
    async fn upsert_area(
        &self,
        area: GeographicAreaUpsert,
    ) -> Result<Option<GeographicAreaRecord>, RepoError>;
}
