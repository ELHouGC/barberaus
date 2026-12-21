use std::{collections::HashMap, error::Error, io, time::Duration};

use async_trait::async_trait;
use reqwest::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use url::Url;

use crate::application::ports::location_resolver::{
    LocationResolver, LocationResolverError, LocationSuggestion, ResolvedLocation,
    ResolvedMobileServiceArea,
};

const SEARCH_RESULT_LIMIT: &str = "5";

pub struct NominatimReverseGeocoder {
    client: reqwest::Client,
    reverse_url: Url,
    search_url: Url,
    lookup_url: Url,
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
        let search_url = base.join("search")?;
        let lookup_url = base.join("lookup")?;

        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .user_agent(concat!(
                env!("CARGO_PKG_NAME"),
                "/",
                env!("CARGO_PKG_VERSION")
            ))
            .build()?;

        Ok(Self {
            client,
            reverse_url,
            search_url,
            lookup_url,
        })
    }

    async fn search_with_country(
        &self,
        query: &str,
        country_code: Option<&str>,
    ) -> Result<Vec<LocationSuggestion>, LocationResolverError> {
        let mut request = self.client.get(self.search_url.clone()).query(&[
            ("format", "jsonv2"),
            ("addressdetails", "1"),
            ("limit", SEARCH_RESULT_LIMIT),
            ("q", query.trim()),
        ]);

        if let Some(country_code) = country_code {
            request = request.query(&[("countrycodes", country_code)]);
        }

        let response = request.send().await?;

        if response.status() == StatusCode::NOT_FOUND {
            return Ok(Vec::new());
        }

        let response = response.error_for_status()?;
        let payload = response.json::<Vec<NominatimSearchResult>>().await?;

        Ok(map_search_response(payload))
    }
}

#[derive(Debug, Deserialize)]
struct NominatimReverseResponse {
    display_name: Option<String>,
    address: Option<NominatimAddress>,
}

#[derive(Debug, Deserialize)]
struct NominatimSearchResult {
    name: Option<String>,
    display_name: Option<String>,
    lat: Option<String>,
    lon: Option<String>,
    address: Option<NominatimAddress>,
    #[serde(default)]
    osm_type: Option<String>,
    #[serde(default)]
    osm_id: Option<i64>,
    #[serde(default, rename = "class", alias = "category")]
    feature_class: Option<String>,
    #[serde(default, rename = "type")]
    feature_type: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NominatimLookupResult {
    display_name: Option<String>,
    #[serde(default)]
    osm_type: Option<String>,
    #[serde(default)]
    osm_id: Option<i64>,
    #[serde(default, rename = "class", alias = "category")]
    feature_class: Option<String>,
    #[serde(default, rename = "type")]
    feature_type: Option<String>,
    #[serde(default)]
    address: Option<NominatimAddress>,
    #[serde(default)]
    extratags: Option<HashMap<String, String>>,
    #[serde(default)]
    geojson: Option<Value>,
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

fn map_address(
    address: Option<NominatimAddress>,
) -> (
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
) {
    let address = address.unwrap_or_default();

    (
        first_non_empty([
            address.city,
            address.town,
            address.village,
            address.municipality,
            address.suburb,
            address.hamlet,
        ]),
        first_non_empty([address.city_district, address.district, address.county]),
        first_non_empty([address.state, address.region]),
        non_empty(address.country),
        non_empty(address.country_code).map(|code| code.to_ascii_lowercase()),
    )
}

fn map_reverse_response(response: NominatimReverseResponse) -> Option<ResolvedLocation> {
    let display_name = non_empty(response.display_name)?;
    let (locality, district, region, country, country_code) = map_address(response.address);

    Some(ResolvedLocation {
        display_name,
        locality,
        district,
        region,
        country,
        country_code,
    })
}

fn parse_coordinate(value: Option<String>, minimum: f64, maximum: f64) -> Option<f64> {
    let coordinate = value?.parse::<f64>().ok()?;
    (coordinate.is_finite() && (minimum..=maximum).contains(&coordinate)).then_some(coordinate)
}

fn map_search_result(result: NominatimSearchResult) -> Option<LocationSuggestion> {
    let display_name = non_empty(result.display_name)?;
    let latitude = parse_coordinate(result.lat, -90.0, 90.0)?;
    let longitude = parse_coordinate(result.lon, -180.0, 180.0)?;
    let (locality, district, region, country, country_code) = map_address(result.address);

    Some(LocationSuggestion {
        name: non_empty(result.name),
        display_name,
        latitude,
        longitude,
        locality,
        district,
        region,
        country,
        country_code,
        osm_type: non_empty(result.osm_type),
        osm_id: result.osm_id,
        feature_class: non_empty(result.feature_class),
        feature_type: non_empty(result.feature_type),
    })
}

fn map_search_response(results: Vec<NominatimSearchResult>) -> Vec<LocationSuggestion> {
    results.into_iter().filter_map(map_search_result).collect()
}

fn map_lookup_result(
    result: NominatimLookupResult,
    expected_osm_type: &str,
    expected_osm_id: i64,
) -> Option<ResolvedMobileServiceArea> {
    let osm_type = non_empty(result.osm_type)?;
    let osm_id = result.osm_id?;

    if !osm_type.eq_ignore_ascii_case(expected_osm_type) || osm_id != expected_osm_id {
        return None;
    }

    // A mobile service area must be an explicit administrative boundary.
    // Centroid nodes and other named OSM features are not silently buffered.
    if !osm_type.eq_ignore_ascii_case("way") && !osm_type.eq_ignore_ascii_case("relation") {
        return None;
    }

    let feature_class = non_empty(result.feature_class)?;
    let feature_type = non_empty(result.feature_type)?;
    if feature_class != "boundary" || feature_type != "administrative" {
        return None;
    }

    let display_name = non_empty(result.display_name)?;
    let geometry = result.geojson?;
    let geometry_type = geometry.get("type")?.as_str()?;
    if !matches!(geometry_type, "Polygon" | "MultiPolygon") {
        return None;
    }

    let coordinates = geometry.get("coordinates")?.as_array()?;
    if coordinates.is_empty() {
        return None;
    }

    let (_, _, _, _, country_code) = map_address(result.address);
    let admin_level = result
        .extratags
        .and_then(|tags| tags.get("admin_level").cloned())
        .and_then(|value| non_empty(Some(value)));

    Some(ResolvedMobileServiceArea {
        osm_type: osm_type.to_ascii_lowercase(),
        osm_id,
        display_name,
        country_code,
        feature_class,
        feature_type,
        admin_level,
        geometry,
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

        Ok(map_reverse_response(payload))
    }

    async fn search(
        &self,
        query: &str,
        country_code_hint: Option<&str>,
    ) -> Result<Vec<LocationSuggestion>, LocationResolverError> {
        // IP-derived country is only a search hint. Try it first, then fall
        // back to an unrestricted query so international searches still work.
        if let Some(country_code) = country_code_hint {
            let country_results = self.search_with_country(query, Some(country_code)).await?;
            if !country_results.is_empty() {
                return Ok(country_results);
            }
        }

        self.search_with_country(query, None).await
    }

    async fn resolve_mobile_service_area(
        &self,
        osm_type: &str,
        osm_id: i64,
    ) -> Result<Option<ResolvedMobileServiceArea>, LocationResolverError> {
        let prefix = match osm_type.to_ascii_lowercase().as_str() {
            "way" => "W",
            "relation" => "R",
            // Nodes have no usable area boundary for this product contract.
            _ => return Ok(None),
        };
        if osm_id <= 0 {
            return Ok(None);
        }

        let osm_reference = format!("{prefix}{osm_id}");
        let response = self
            .client
            .get(self.lookup_url.clone())
            .query(&[
                ("format", "jsonv2"),
                ("addressdetails", "1"),
                ("extratags", "1"),
                ("polygon_geojson", "1"),
                ("osm_ids", osm_reference.as_str()),
            ])
            // Geometry lookups can be slower than autocomplete/reverse lookup.
            .timeout(Duration::from_secs(20))
            .send()
            .await?;

        if response.status() == StatusCode::NOT_FOUND {
            return Ok(None);
        }

        let response = response.error_for_status()?;
        let payload = response.json::<Vec<NominatimLookupResult>>().await?;

        Ok(payload
            .into_iter()
            .find_map(|result| map_lookup_result(result, osm_type, osm_id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_search_results(json: &str) -> Vec<LocationSuggestion> {
        let payload: Vec<NominatimSearchResult> = serde_json::from_str(json).unwrap();
        map_search_response(payload)
    }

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

        let location = map_reverse_response(payload).unwrap();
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

        let location = map_reverse_response(payload).unwrap();
        assert_eq!(location.locality.as_deref(), Some("Kouba"));
        assert_eq!(location.district.as_deref(), Some("Algiers"));
    }

    #[test]
    fn maps_search_results_with_centroid_coordinates_and_address_details() {
        let locations = parse_search_results(
            r#"[
                {
                    "name": "Bab El Oued",
                    "display_name": "Bab El Oued, Algiers, Algeria",
                    "lat": "36.7861",
                    "lon": "3.0456",
                    "address": {
                        "city": "Algiers",
                        "city_district": "Bab El Oued",
                        "country": "Algeria",
                        "country_code": "DZ"
                    }
                }
            ]"#,
        );

        assert_eq!(locations.len(), 1);
        assert_eq!(locations[0].name.as_deref(), Some("Bab El Oued"));
        assert_eq!(locations[0].latitude, 36.7861);
        assert_eq!(locations[0].longitude, 3.0456);
        assert_eq!(locations[0].locality.as_deref(), Some("Algiers"));
        assert_eq!(locations[0].country_code.as_deref(), Some("dz"));
    }

    #[test]
    fn maps_stable_osm_identity_and_feature_classification_when_present() {
        let locations = parse_search_results(
            r#"[
                {
                    "name": "Example Municipality",
                    "display_name": "Example Municipality, Example Region, Example Country",
                    "lat": "36.7",
                    "lon": "3.0",
                    "osm_type": "relation",
                    "osm_id": 123456,
                    "class": "boundary",
                    "type": "administrative",
                    "address": {
                        "country": "Example Country",
                        "country_code": "XY"
                    }
                },
                {
                    "name": "Legacy Category Field",
                    "display_name": "Legacy Category Field",
                    "lat": "36.8",
                    "lon": "3.1",
                    "category": "boundary",
                    "type": "administrative"
                }
            ]"#,
        );

        assert_eq!(locations.len(), 2);
        assert_eq!(locations[0].osm_type.as_deref(), Some("relation"));
        assert_eq!(locations[0].osm_id, Some(123456));
        assert_eq!(locations[0].feature_class.as_deref(), Some("boundary"));
        assert_eq!(locations[0].feature_type.as_deref(), Some("administrative"));

        assert_eq!(locations[1].osm_type, None);
        assert_eq!(locations[1].osm_id, None);
        assert_eq!(locations[1].feature_class.as_deref(), Some("boundary"));
        assert_eq!(locations[1].feature_type.as_deref(), Some("administrative"));
    }

    #[test]
    fn resolves_only_matching_administrative_way_or_relation_polygons() {
        let payload: Vec<NominatimLookupResult> = serde_json::from_str(
            r#"[
                {
                    "display_name": "Example Municipality, Example Country",
                    "osm_type": "relation",
                    "osm_id": 123456,
                    "category": "boundary",
                    "type": "administrative",
                    "address": { "country_code": "XY" },
                    "extratags": { "admin_level": "8" },
                    "geojson": {
                        "type": "MultiPolygon",
                        "coordinates": [[[[3.0, 36.0], [3.1, 36.0], [3.1, 36.1], [3.0, 36.0]]]]
                    }
                }
            ]"#,
        )
        .unwrap();

        let area = map_lookup_result(payload.into_iter().next().unwrap(), "relation", 123456)
            .unwrap();
        assert_eq!(area.osm_type, "relation");
        assert_eq!(area.osm_id, 123456);
        assert_eq!(area.country_code.as_deref(), Some("xy"));
        assert_eq!(area.feature_class, "boundary");
        assert_eq!(area.feature_type, "administrative");
        assert_eq!(area.admin_level.as_deref(), Some("8"));
        assert_eq!(area.geometry["type"], "MultiPolygon");
    }

    #[test]
    fn rejects_nodes_non_administrative_objects_and_non_polygon_geometry() {
        let cases = [
            (
                r#"{"display_name":"Node","osm_type":"node","osm_id":1,"category":"boundary","type":"administrative","geojson":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}}"#,
                "node",
                1,
            ),
            (
                r#"{"display_name":"Amenity","osm_type":"way","osm_id":2,"category":"amenity","type":"townhall","geojson":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}}"#,
                "way",
                2,
            ),
            (
                r#"{"display_name":"Point","osm_type":"relation","osm_id":3,"category":"boundary","type":"administrative","geojson":{"type":"Point","coordinates":[0,0]}}"#,
                "relation",
                3,
            ),
            (
                r#"{"display_name":"Empty","osm_type":"relation","osm_id":4,"category":"boundary","type":"administrative","geojson":{"type":"MultiPolygon","coordinates":[]}}"#,
                "relation",
                4,
            ),
        ];

        for (json, osm_type, osm_id) in cases {
            let result: NominatimLookupResult = serde_json::from_str(json).unwrap();
            assert!(map_lookup_result(result, osm_type, osm_id).is_none());
        }
    }

    #[test]
    fn rejects_lookup_result_when_osm_identity_does_not_match_selection() {
        let result: NominatimLookupResult = serde_json::from_str(
            r#"{
                "display_name":"Example",
                "osm_type":"way",
                "osm_id":99,
                "category":"boundary",
                "type":"administrative",
                "geojson":{"type":"Polygon","coordinates":[[[0,0],[1,0],[1,1],[0,0]]]}
            }"#,
        )
        .unwrap();

        assert!(map_lookup_result(result, "way", 100).is_none());
    }

    #[test]
    fn drops_search_results_with_missing_or_invalid_coordinates() {
        let locations = parse_search_results(
            r#"[
                {"display_name":"Missing coordinates","lat":null,"lon":"3.0"},
                {"display_name":"Out of range","lat":"91.0","lon":"3.0"},
                {"display_name":"Non-finite","lat":"NaN","lon":"3.0"},
                {"display_name":"Valid","lat":"36.7","lon":"3.0"}
            ]"#,
        );

        assert_eq!(locations.len(), 1);
        assert_eq!(locations[0].display_name, "Valid");
    }

    #[test]
    fn empty_or_unmapped_reverse_response_is_not_a_location_match() {
        let payload: NominatimReverseResponse =
            serde_json::from_str(r#"{"display_name":"  ","address":{}}"#).unwrap();

        assert!(map_reverse_response(payload).is_none());
    }

    #[test]
    fn rejects_non_http_base_urls() {
        assert!(NominatimReverseGeocoder::new("file:///tmp/nominatim").is_err());
    }
}
