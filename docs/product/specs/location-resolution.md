# Specification — Client Location Resolution

**Status:** A4.1 location-resolution contract; nearby barber discovery is defined in [barber-discovery.md](barber-discovery.md). The client position remains transient and is intentionally not persisted.

## User outcome

A client can set their search area in either of two ways:

1. Request device location, have Barberaus reverse-resolve it through the configured self-hosted Nominatim service, then explicitly confirm the suggested area.
2. Decline device location access, type a city or area, receive matching place suggestions, select one, and explicitly confirm it.

The manual search path does not request location permission. A free-text fallback remains available when the user does not select a geocoded result.

## Reverse request and response

Authenticated endpoint:

`POST /api/v1/me/location/reverse`

Request body:

```json
{
  "latitude": 36.75,
  "longitude": 3.05
}
```

The backend validates finite WGS84 coordinates: latitude is between -90 and 90; longitude is between -180 and 180.

Successful response data contains:
- `display_name`: Nominatim's human-readable result.
- `locality`: first available value in city, town, village, municipality, suburb, hamlet order.
- `district`: first available value in city_district, district, county order.
- `region`: state or region.
- `country` and `country_code`.

A missing reverse result is returned as `LOCATION_NOT_FOUND`. Missing configuration, timeout, or upstream failure is returned as `SERVICE_UNAVAILABLE`; raw upstream details are not exposed to the client.

## Text-search request and response

Authenticated endpoint:

`POST /api/v1/me/location/search`

Request body:

```json
{
  "query": "Bab El Oued, Algiers"
}
```

- The query is trimmed and must contain 3–100 characters.
- The client waits 400 ms after typing stops before requesting suggestions.
- The backend uses the configured local Nominatim `/search` endpoint with `format=jsonv2`, `addressdetails=1`, and a maximum of five results.
- Results contain an optional place name, display name, WGS84 centroid coordinates, locality, district, region, country, and country code.
- Results without a usable display name or finite in-range coordinates are discarded.
- A successful search with no matches returns an empty array, not a not-found error.
- The search is not restricted to Algeria in application code. Its available geographic coverage is determined by the data imported into the configured Nominatim instance.

## Network-country hint

The API can use the Cloudflare `CF-IPCountry` header as an initial country hint when the service is deployed behind Cloudflare.

- It is disabled by default. Enable it with `TRUST_CLOUDFLARE_IP_COUNTRY=true` only when the API origin is protected so requests cannot bypass Cloudflare and forge the header.
- The header is normalized as a two-letter ISO 3166-1 alpha-2 code. Unknown (`XX`), Tor (`T1`), malformed, or absent values are ignored.
- The backend first asks Nominatim for matches restricted to that country. If there are no matches, it retries the query without a country restriction. This provides a useful local-first default without making an international search impossible.
- Nominatim's `countrycodes` parameter is a hard result filter, not a soft ranking preference. The unrestricted fallback is therefore intentional.
- This is an IP/network-derived estimate only. It is a search optimization hint, never a substitute for user confirmation, device GPS, or a source of exact coordinates.
- When the API is not behind Cloudflare, leave this setting disabled. A different trusted edge country signal or a server-side GeoIP database can be added when the production ingress is selected; do not trust arbitrary client-supplied country codes.

## Confirmation and boundaries

- GPS coordinates are requested only after the user taps the device-location action.
- A reverse-geocoded result is only a suggestion until the user taps **Use this area**.
- Text search does not request device location permission.
- A text-search result is only a suggestion until the user selects it and taps **Use selected area**. The selected place's returned centroid coordinates and a concise place label are then placed in the transient onboarding store.
- If the user uses the free-text fallback without selecting a result, the text may remain as a manual label, but it has no coordinates and must not trigger a radius-based barber search. Do not invent coordinates for an un-geocoded string.
- Search suggestions are protected by authentication, debounced on the client, limited to five results, and stale responses must not overwrite results for newer input.
- The selected point is held only in the active discovery view. It is not written to the client profile, CQRS events, user_views, or another persistent client-location table. The discovery screen clears the prior point on each entry so the client chooses an area again.
- The selected radius is a transient discovery control. Confirming a geocoded point immediately requests real nearby barber profiles from the authenticated PostGIS search endpoint; changing the radius repeats that query.
- Free-text manual fallback remains coordinate-free. It can be retained as a display label, but the user must select a geocoded suggestion or confirm the GPS reverse result before barber discovery can run.
- No demo barber records are used. An empty list is expected until genuine public barber profiles and verified branch positions are manually provisioned. See [barber-discovery.md](barber-discovery.md) and [the provisioning guide](../../operations/barber-discovery-provisioning.md).
- The UI displays OpenStreetMap contributor attribution when showing reverse-geocoded or text-search results.

## Client UI integration

The location experience is presented inline in the discovery step rather than in the general discovery-filter sheet.

- The editable location card contains the search input, a compact autocomplete dropdown anchored directly below it, a current-location action, and one confirmation action.
- The suggestion dropdown overlays the content below the input instead of expanding the page layout. It shows up to five results as compact text rows with the place name and contextual Nominatim display name.
- Loading, no-match, and upstream-unavailable states stay inside the dropdown. The manual text option remains available when no result is selected or place search is unavailable.
- The keyboard interaction supports ArrowUp/ArrowDown selection, Enter to select the focused result, and Escape to close the dropdown. Touch selection must keep the input stable while the suggestion is tapped.
- Selecting a Nominatim suggestion does not immediately change the active search area. The user confirms it; only then is its returned centroid and place label placed into transient Pinia state.
- A manual text confirmation stores the text only and clears prior coordinates so an old verified point cannot be retained accidentally.
- Tapping **Use my current location** immediately starts the native authorization flow; do not show a second in-app permission/rationale prompt. On Android, request the runtime location permission first even when device-wide Location Services are off, then check the system switch. On iOS, request When-In-Use authorization when the system-wide Location Services switch permits it; when that global switch is off, iOS cannot present the app-specific authorization sheet and the native bridge returns `services-disabled` so the existing **Turn on Location Services** dialog is shown. After authorization, check device-wide services, retrieve coordinates, and reverse-resolve through the configured Nominatim instance. The result remains pending until the user confirms the resolved area. Do not duplicate the settings dialog with an inline warning in the location card.
- When device-wide Location Services are disabled, show the existing location-services dialog. Android opens the system Location settings screen. iOS opens Barberaus's app-specific Settings page; the dialog explains that the user may need to navigate manually to **Settings → Privacy & Security → Location Services**, because the app cannot open that global page directly. Returning to the app retries location acquisition.
- The location card retains the inline autocomplete and GPS-confirmation behavior. Barber discovery is now connected to the real search response; cards display only supplied profile, specialty, branch, and calculated distance fields. Ratings, availability, and follow controls are not shown without trusted backing data.

## Runtime configuration and global coverage

Set `NOMINATIM_BASE_URL` in the Rust API environment. For the API running on the host while Nominatim runs in the Compose container, use `http://127.0.0.1:8081`. For an API running inside the same Compose network, use `http://nominatim:8080`.

The application calls only the configured self-hosted Nominatim instance. The current development Nominatim import is Algeria-only; adding country detection does not make other countries searchable. Whole-world production coverage requires an explicit Nominatim data/deployment strategy (planet import or appropriately maintained regional instances), sufficient storage/compute, and an update process. This is infrastructure scope, not part of the autocomplete UI slice.

Because Nominatim receives reverse coordinates and text-search query strings, its HTTP access logs may contain this input and must follow the same access and retention controls as other location data. The API does not persist these request values in Barberaus application data.
