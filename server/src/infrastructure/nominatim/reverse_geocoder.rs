use std::{error::Error, io, time::Duration};

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use url::Url;

use crate::application::ports::location_resolver::{
    LocationResolver, LocationResolverError, ResolvedLocation,
};

pub struct NominatimReverseGeocoder {
    client: reqwest::Client,
    reverse_url: Url,
}

impl NominatimReverseGeocoder {
    pub fn new(base_url: &str) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let mut base = Url::parse(base_url)?;
        if !matches!(base.scheme(), "http" | "https")
            || base.host_str().is_none()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(Box::new(io::Error::new(
                io::ErrorKind::InvalidInput,
                "NOMINATIM_BASE_URL must be an HTTP(S) base URL without query or fragment",
            )));
        }

        let base_path = format!("{}/", base.path().trim_end_matches('/'));
        base.set_path(&base_path);
        let reverse_url = base.join("reverse")?;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent(concat!(env!("CARGO_PKG_NAME"), "/", env!("CARGO_PKG_VERSION")))
            .build()?;

        Ok(Self {
            client,
            reverse_url,
        })
    }
}

#[derive(Debug, Deserialize)]
struct NominatimReverseResponse {
    display_name: Option<String>,
    address: Option<NominatimAddress>,
}

#[derive(Debug, Default, Deserialize)]
struct NominatimAddress {
    city: Option<String>,
    town: Option<String>,
    village: Option<String>,
    municipality: Option<String>,
    suburb: Option<String>,
    hamlet: Option<String>,
    city_district: Option<String>,
    district: Option<String>,
    county: Option<String>,
    state: Option<String>,
    region: Option<String>,
    country: Option<String>,
    country_code: Option<String>,
}

fn non_empty(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

fn first_non_empty(values: impl IntoIterator<Item = Option<String>>) -> Option<String> {
    values.into_iter().find_map(non_empty)
}

fn map_response(response: NominatimReverseResponse) -> Option<ResolvedLocation> {
    let display_name = non_empty(response.display_name)?;
    let address = response.address.unwrap_or_default();

    Some(ResolvedLocation {
        display_name,
        locality: first_non_empty([
            address.city,
            address.town,
            address.village,
            address.municipality,
            address.suburb,
            address.hamlet,
        ]),
        district: first_non_empty([
            address.city_district,
            address.district,
            address.county,
        ]),
        region: first_non_empty([address.state, address.region]),
        country: non_empty(address.country),
        country_code: non_empty(address.country_code).map(|code| code.to_ascii_lowercase()),
    })
}

#[async_trait]
impl LocationResolver for NominatimReverseGeocoder {
    async fn reverse(
        &self,
        latitude: f64,
        longitude: f64,
    ) -> Result<Option<ResolvedLocation>, LocationResolverError> {
        // Coordinates are sent only to the configured local Nominatim service.
        // They are intentionally not logged or persisted by this endpoint.
        let latitude = latitude.to_string();
        let longitude = longitude.to_string();

        let response = self
            .client
            .get(self.reverse_url.clone())
            .query(&[
                ("format", "jsonv2"),
                ("addressdetails", "1"),
                ("lat", latitude.as_str()),
                ("lon", longitude.as_str()),
            ])
            .send()
            .await?;

        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }

        let response = response.error_for_status()?;
        let payload = response.json::<NominatimReverseResponse>().await?;

        Ok(map_response(payload))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_city_and_administrative_address_fields() {
        let payload: NominatimReverseResponse = serde_json::from_str(
            r#"{
                "display_name": "Bab El Oued, Algiers, Algeria",
                "address": {
                    "city": "Algiers",
                    "city_district": "Bab El Oued",
                    "state": "Algiers Province",
                    "country": "Algeria",
                    "country_code": "DZ"
                }
            }"#,
        )
        .unwrap();

        let location = map_response(payload).unwrap();
        assert_eq!(location.locality.as_deref(), Some("Algiers"));
        assert_eq!(location.district.as_deref(), Some("Bab El Oued"));
        assert_eq!(location.region.as_deref(), Some("Algiers Province"));
        assert_eq!(location.country.as_deref(), Some("Algeria"));
        assert_eq!(location.country_code.as_deref(), Some("dz"));
    }

    #[test]
    fn uses_town_when_city_is_absent_and_display_name_is_fallback() {
        let payload: NominatimReverseResponse = serde_json::from_str(
            r#"{
                "display_name": "A local place",
                "address": {
                    "town": "Kouba",
                    "county": "Algiers"
                }
            }"#,
        )
        .unwrap();

        let location = map_response(payload).unwrap();
        assert_eq!(location.locality.as_deref(), Some("Kouba"));
        assert_eq!(location.district.as_deref(), Some("Algiers"));
    }

    #[test]
    fn empty_or_unmapped_response_is_not_a_location_match() {
        let payload: NominatimReverseResponse =
            serde_json::from_str(r#"{"display_name":"  ","address":{}}"#).unwrap();

        assert!(map_response(payload).is_none());
    }

    #[test]
    fn rejects_non_http_base_urls() {
        assert!(NominatimReverseGeocoder::new("file:///tmp/nominatim").is_err());
    }
}
