use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::HeaderMap,
};

use crate::{
    application::error::{AppError, Violation},
    state::AppState,
    transport::{
        dto::location::{
            LocationSearchSuggestionResponse, ReverseLocationRequest, ReverseLocationResponse,
            SearchLocationRequest,
        },
        http::extractors::auth_context::AuthContext,
        response::ApiResponse,
    },
};

fn trusted_network_country(headers: &HeaderMap, trust_cloudflare_header: bool) -> Option<String> {
    if !trust_cloudflare_header {
        return None;
    }

    let country = headers.get("cf-ipcountry")?.to_str().ok()?.trim();
    if country.len() != 2 || !country.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return None;
    }

    let country = country.to_ascii_lowercase();
    // Cloudflare uses XX for unknown and T1 for Tor exit nodes.
    if country == "xx" || country == "t1" {
        return None;
    }

    Some(country)
}

pub async fn handle_reverse_location(
    State(state): State<AppState>,
    _auth: AuthContext,
    payload: Result<Json<ReverseLocationRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<ReverseLocationResponse>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    let request = payload.validate()?;

    let resolved = state
        .location_resolution
        .reverse(request.latitude, request.longitude)
        .await?;

    Ok(Json(ApiResponse::success(resolved.into())))
}

pub async fn handle_search_locations(
    State(state): State<AppState>,
    _auth: AuthContext,
    headers: HeaderMap,
    payload: Result<Json<SearchLocationRequest>, JsonRejection>,
) -> Result<Json<ApiResponse<Vec<LocationSearchSuggestionResponse>>>, AppError> {
    let Json(payload) = payload.map_err(|_| {
        AppError::Validation(vec![Violation {
            pointer: "/".to_string(),
            key: "validation.invalid_json",
        }])
    })?;
    let request = payload.validate()?;

    let country_hint =
        trusted_network_country(&headers, state.config.trust_cloudflare_ip_country);
    let suggestions = state
        .location_resolution
        .search(&request.query, country_hint.as_deref())
        .await?;

    Ok(Json(ApiResponse::success(
        suggestions.into_iter().map(Into::into).collect(),
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_network_country_unless_cloudflare_trust_is_enabled() {
        let mut headers = HeaderMap::new();
        headers.insert("cf-ipcountry", "DZ".parse().unwrap());

        assert_eq!(trusted_network_country(&headers, false), None);
    }

    #[test]
    fn accepts_valid_cloudflare_country_code_and_normalizes_case() {
        let mut headers = HeaderMap::new();
        headers.insert("cf-ipcountry", "DZ".parse().unwrap());

        assert_eq!(
            trusted_network_country(&headers, true).as_deref(),
            Some("dz")
        );
    }

    #[test]
    fn ignores_unknown_tor_and_malformed_country_codes() {
        for value in ["XX", "T1", "DZA", "1Z"] {
            let mut headers = HeaderMap::new();
            headers.insert("cf-ipcountry", value.parse().unwrap());

            assert_eq!(trusted_network_country(&headers, true), None);
        }
    }
}
