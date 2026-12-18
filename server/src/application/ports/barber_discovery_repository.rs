use async_trait::async_trait;
use uuid::Uuid;

use super::repo_error::RepoError;

#[derive(Debug, Clone, PartialEq)]
pub struct NearbyBarberRecord {
    pub barber_id: Uuid,
    pub display_name: String,
    pub business_name: Option<String>,
    pub profile_image_url: Option<String>,
    pub profile_image_alt: Option<String>,
    pub specialties: Vec<String>,
    pub follower_count: i32,
    pub rating: Option<f64>,
    pub available: Option<bool>,
    pub location_name: Option<String>,
    pub location_address: Option<String>,
    pub distance_km: f64,
}

/// Read-only contract for finding published barber profiles around a transient
/// client-supplied search point. The client search point is never persisted.
#[async_trait]
pub trait BarberDiscoveryRepository: Send + Sync {
    async fn search_nearby(
        &self,
        latitude: f64,
        longitude: f64,
        radius_km: i32,
    ) -> Result<Vec<NearbyBarberRecord>, RepoError>;

    /// Checks the canonical barber profile by barber_id, never through an account view.
    async fn profile_exists(&self, barber_id: Uuid) -> Result<bool, RepoError>;
}
