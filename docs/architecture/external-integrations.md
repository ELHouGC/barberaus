# External Integrations and Native Capabilities

## Cloudinary

Current avatar flow:
1. Authenticated client requests upload signature metadata from the API.
2. Server creates a scoped signature for the user's folder.
3. Client uploads image bytes directly to Cloudinary.
4. Client submits the image URL and crop metadata to the API.
5. Server validates that the URL belongs to the configured Cloudinary host/cloud and the current user's folder before recording the avatar update.

Do not expose Cloudinary API secrets to the client.

## Email — Resend

The server uses a console sender in development and Resend in production for email verification. Production sender configuration and domain readiness are deployment concerns.

## Nominatim

### Current repository state

The repository contains only server/src/infrastructure/nominatim/.env.example. It describes a possible self-hosted Nominatim deployment using an Algeria OpenStreetMap PBF extract, address import style, and replication settings. The source tree does not contain an active provider adapter, configured Nominatim base URL, application API route, or client call. The sample file is not evidence that an instance is deployed or running.

The client already obtains device coordinates using the Tauri geolocation plugin. The missing integration is reverse geocoding those coordinates into a locality/administrative area.

### Planned integration boundary

- Keep the provider behind a backend infrastructure adapter and configurable base URL.
- Do not call Nominatim directly from the mobile client.
- Use reverse geocoding for explicit user-triggered coordinate resolution; do not implement public-Nominatim client-side autocomplete.
- Return a small application DTO rather than exposing the provider's full response shape.
- Present the resolved place as a candidate; do not assume the nearest indexed OSM object is the exact address for the supplied coordinate.
- Ask the user to confirm/correct the result before deciding which profile location data is persisted.
- Cache lookups, throttle requests and keep provider switching possible without a mobile app release.
- Avoid logging precise coordinates or other unnecessary location data.
- Display OpenStreetMap/Nominatim attribution in the client when the provider's data is displayed.

### Public service policy

The public nominatim.openstreetmap.org service permits at most one request per second for the whole application, requires an identifying User-Agent or Referer and visible attribution, recommends a proxy and caching, and prohibits autocomplete. It is a donated public service, not a commercial production SLA. The public policy may change, and commercial applications should have a provider-switching plan. Prefer the self-hosted instance described in the repo sample if it is deployed and can meet operational needs; otherwise evaluate an appropriate hosted provider.

References:
- [Nominatim usage policy](https://operations.osmfoundation.org/policies/nominatim/)
- [Reverse API documentation](https://nominatim.org/release-docs/latest/api/Reverse/)
- [Search API documentation](https://nominatim.org/release-docs/latest/api/Search/)

This planned feature is position-to-place resolution only. It does not automatically include barber search, discovery, autocomplete, maps or booking.

## Tauri native capabilities

The client currently includes:
- Camera plugin.
- Dialog/filesystem-based gallery selection.
- HTTP plugin for native API transport.
- Geolocation plugin.
- Local location-settings plugin for native settings navigation.

The current client validator accepts JPEG, PNG and WebP up to 5 MB as a client-side usability check. Server/provider validation remains authoritative.

## Platform verification

Android and iOS plugin behavior, permissions, app lifecycle, and networking must be tested independently. Source configuration does not prove native compatibility.

## Not integrated

Stripe and subscription/payment flows are not part of the current Barberaus implementation or V1 scope.
