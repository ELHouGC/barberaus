use std::{io, sync::Arc};

use crate::{
    application::{
        error::{AppError, Resource},
        ports::location_resolver::{LocationResolver, ResolvedLocation},
    },
};

pub struct LocationResolutionService {
    resolver: Option<Arc<dyn LocationResolver>>,
}

impl LocationResolutionService {
    pub fn new(resolver: Option<Arc<dyn LocationResolver>>) -> Self {
        Self { resolver }
    }

    pub async fn reverse(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> Result<ResolvedLocation, AppError> {
        let resolver = self.resolver.as_ref().ok_or_else(|| {
            AppError::unavailable(
                "nominatim",
                io::Error::new(
                    io::ErrorKind::NotConnected,
                    "NOMINATIM_BASE_URL is not configured",
                ),
            )
        })?;

        resolver
            .reverse(latitude, longitude)
            .await
            .map_err(|error| AppError::unavailable("nominatim", error))?
            .ok_or(AppError::NotFound(Resource::Location))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::application::ports::location_resolver::{
        LocationResolver, LocationResolverError,
    };

    #[tokio::test]
    async fn missing_resolver_is_reported_as_dependency_unavailable() {
        let service = LocationResolutionService::new(None);
        let result = service.reverse(36.75, 3.05).await;

        assert!(matches!(
            result,
            Err(AppError::Unavailable {
                dependency: "nominatim",
                ..
            })
        ));
    }

    struct NoMatchResolver;

    #[async_trait::async_trait]
    impl LocationResolver for NoMatchResolver {
        async fn reverse(
            &self,
            _latitude: f64,
            _longitude: f64,
        ) -> Result<Option<ResolvedLocation>, LocationResolverError> {
            Ok(None)
        }
    }

    #[tokio::test]
    async fn missing_nominatim_match_is_a_location_not_found_error() {
        let service = LocationResolutionService::new(Some(Arc::new(NoMatchResolver)));
        let result = service.reverse(36.75, 3.05).await;

        assert!(matches!(
            result,
            Err(AppError::NotFound(Resource::Location))
        ));
    }
}
