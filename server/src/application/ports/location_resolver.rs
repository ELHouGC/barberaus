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

#[async_trait]
pub trait LocationResolver: Send + Sync {
    async fn reverse(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> Result<Option<ResolvedLocation>, LocationResolverError>;
}
