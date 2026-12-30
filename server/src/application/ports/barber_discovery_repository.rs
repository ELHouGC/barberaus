use async_trait::async_trait;
use uuid::Uuid;

use super::repo_error::RepoError;

#[derive(Debug, Clone, PartialEq)]
pub enum BarberWorkArrangementRecord {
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
    /// Nearest qualifying physical branch. Mobile-only results have no branch.
    pub location_name: Option<String>,
    pub location_address: Option<String>,
    /// Distance to the nearest qualifying physical branch, never a mobile-service distance.
    pub distance_km: Option<f64>,
    /// Every shop branch and mobile service area that makes this barber eligible.
    pub work_arrangements: Vec<BarberWorkArrangementRecord>,
}

/// Read-only contract for finding listed barber profiles around a transient
/// client-supplied point through either eligible shop branches or mobile
/// service-area polygons. The client search point is never persisted.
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
