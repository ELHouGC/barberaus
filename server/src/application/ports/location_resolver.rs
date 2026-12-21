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
}
