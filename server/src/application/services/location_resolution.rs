use std::{io, sync::Arc};

use crate::application::{
    error::{AppError, Resource},
    ports::location_resolver::{
        LocationResolver, LocationSuggestion, ResolvedLocation, ResolvedMobileServiceArea,
    },
};

pub struct LocationResolutionService {
    resolver: Option<Arc<dyn LocationResolver>>,
}

impl LocationResolutionService {
    pub fn new(resolver: Option<Arc<dyn LocationResolver>>) -> Self {
        Self { resolver }
    }

    fn resolver(&self) -> Result<&Arc<dyn LocationResolver>, AppError> {
        self.resolver.as_ref().ok_or_else(|| {
            AppError::unavailable(
                "nominatim",
                io::Error::new(
                    io::ErrorKind::NotConnected,
                    "NOMINATIM_BASE_URL is not configured",
                ),
            )
        })
    }

    pub async fn reverse(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> Result<ResolvedLocation, AppError> {
        self.resolver()?
            .reverse(latitude, longitude)
            .await
            .map_err(|error| AppError::unavailable("nominatim", error))?
            .ok_or(AppError::NotFound(Resource::Location))
    }

    pub async fn search(
        &self,
        query: &str,
        country_code_hint: Option<&str>,
    ) -> Result<Vec<LocationSuggestion>, AppError> {
        self.resolver()?
            .search(query, country_code_hint)
            .await
            .map_err(|error| AppError::unavailable("nominatim", error))
    }

    pub async fn resolve_mobile_service_area(
        &self,
        osm_type: &str,
        osm_id: i64,
    ) -> Result<ResolvedMobileServiceArea, AppError> {
        self.resolver()?
            .resolve_mobile_service_area(osm_type, osm_id)
            .await
            .map_err(|error| AppError::unavailable("nominatim", error))?
            .ok_or(AppError::NotFound(Resource::Location))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::application::ports::location_resolver::{LocationResolver, LocationResolverError};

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
            Ok(None)
        }
    }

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

    #[tokio::test]
    async fn missing_nominatim_match_is_a_location_not_found_error() {
        let service = LocationResolutionService::new(Some(Arc::new(NoMatchResolver)));
        let result = service.reverse(36.75, 3.05).await;

        assert!(matches!(
            result,
            Err(AppError::NotFound(Resource::Location))
        ));
    }

    #[tokio::test]
    async fn unresolved_mobile_service_area_is_reported_as_not_found() {
        let service = LocationResolutionService::new(Some(Arc::new(NoMatchResolver)));
        let result = service.resolve_mobile_service_area("relation", 123).await;

        assert!(matches!(
            result,
            Err(AppError::NotFound(Resource::Location))
        ));
    }

    #[tokio::test]
    async fn mobile_service_area_lookup_requires_the_configured_resolver() {
        let service = LocationResolutionService::new(None);
        let result = service.resolve_mobile_service_area("relation", 123).await;

        assert!(matches!(
            result,
            Err(AppError::Unavailable {
                dependency: "nominatim",
                ..
            })
        ));
    }

    #[tokio::test]
    async fn text_search_returns_an_empty_list_when_no_places_match() {
        let service = LocationResolutionService::new(Some(Arc::new(NoMatchResolver)));
        let result = service.search("No such place", Some("dz")).await.unwrap();

        assert!(result.is_empty());
    }

    #[tokio::test]
    async fn text_search_requires_the_configured_resolver() {
        let service = LocationResolutionService::new(None);
        let result = service.search("Algiers", None).await;

        assert!(matches!(
            result,
            Err(AppError::Unavailable {
                dependency: "nominatim",
                ..
            })
        ));
    }
}
