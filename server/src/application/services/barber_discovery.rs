use std::sync::Arc;

use crate::application::{
    error::AppError,
    ports::barber_discovery_repository::{
        BarberDiscoveryRepository,
        NearbyBarberRecord,
    },
};

pub struct BarberDiscoveryService {
    repository: Arc<dyn BarberDiscoveryRepository>,
}

impl BarberDiscoveryService {
    pub fn new(repository: Arc<dyn BarberDiscoveryRepository>) -> Self {
        Self { repository }
    }

    pub async fn search_nearby(
        &self,
        latitude: f64,
        longitude: f64,
        radius_km: i32,
    ) -> Result<Vec<NearbyBarberRecord>, AppError> {
        self.repository
            .search_nearby(latitude, longitude, radius_km)
            .await
            .map_err(AppError::from)
    }
}
