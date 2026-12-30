use std::error::Error;

use async_trait::async_trait;

pub type LocationResolverError = Box<dyn Error + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedLocation {
    pub display_name: String,
    pub locality: Option<String>,
    pub district: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LocationSuggestion {
    pub name: Option<String>,
    pub display_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub locality: Option<String>,
    pub district: Option<String>,
    pub region: Option<String>,
    pub country: Option<String>,
    pub country_code: Option<String>,
    /// Stable OpenStreetMap object identity when the result represents an OSM object.
    pub osm_type: Option<String>,
    pub osm_id: Option<i64>,
    /// Nominatim feature classification (for example boundary/administrative).
    pub feature_class: Option<String>,
    pub feature_type: Option<String>,
}

/// A selected, server-resolved administrative area suitable for local
/// barber mobile-service coverage. Geometry is GeoJSON from the geocoder and
/// must still be validated by PostGIS before it is persisted.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedMobileServiceArea {
    pub osm_type: String,
    pub osm_id: i64,
    pub display_name: String,
    pub country_code: Option<String>,
    pub feature_class: String,
    pub feature_type: String,
    pub admin_level: Option<String>,
    pub geometry: serde_json::Value,
}

#[async_trait]
pub trait LocationResolver: Send + Sync {
    async fn reverse(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> Result<Option<ResolvedLocation>, LocationResolverError>;

    async fn search(
        &self,
        query: &str,
        country_code_hint: Option<&str>,
    ) -> Result<Vec<LocationSuggestion>, LocationResolverError>;

    /// Resolves one explicitly selected OSM way/relation into an administrative
    /// polygon. Nodes, non-administrative objects and objects without geometry
    /// are not mobile-service areas.
    async fn resolve_mobile_service_area(
        &self,
        osm_type: &str,
        osm_id: i64,
    ) -> Result<Option<ResolvedMobileServiceArea>, LocationResolverError>;
}
