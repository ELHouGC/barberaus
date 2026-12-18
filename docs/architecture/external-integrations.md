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

## Nominatim — self-hosted local service

### Existing infrastructure

The repository already defines a local Nominatim service in server/docker-compose.yml:

| Setting | Current Compose configuration |
|---|---|
| Image | mediagis/nominatim:5.3 |
| Container API port | 8080 |
| Host binding | 127.0.0.1:8081:8080 |
| Health check | GET http://localhost:8080/status inside the container |
| Persistent data | Named volume nominatim_data mounted at /var/lib/postgresql/16/main |
| Runtime env file | server/src/infrastructure/nominatim/.env |
| Example development dataset | Algeria Geofabrik PBF (resource-constrained local extract only; not product scope) |
| Example import style | address |
| Example import threads | 2 |
| Example update mode | none |

The committed .env.example documents the expected runtime environment. It uses an Algeria PBF URL, address import style, two threads and disabled replication updates by default because the development machine has limited storage/compute capacity. This local extract does not define supported countries or product scope; the development database may be re-imported with a larger or different extract when needed. The actual runtime .env is not committed and must remain secret/local configuration.

When the Barberaus API runs directly on the host, its Nominatim base URL will normally be http://127.0.0.1:8081. If the API later runs as a service on the same Compose network, use http://nominatim:8080. Make the base URL configurable; do not bake either topology into code. The current Compose file does not include the Barberaus API service itself.

This repository configuration establishes the intended local service. Container health and actual imported-data coverage must still be verified in the target development environment before calling the integration complete.

### Existing application integration and B2 extension

- The mobile client obtains coordinates only after an explicit user action through the native geolocation plugin.
- The authenticated client sends coordinates to Barberaus; the backend calls the configured self-hosted Nominatim instance. The mobile client does not call Nominatim directly.
- The integrated API exposes authenticated reverse lookup and text place search. The current adapter maps provider data into a small Barberaus DTO with locality/city, district, region, country, country code, display label, and coordinates where applicable; raw provider responses are not the product contract.
- Reverse lookup and text-search results are suggestions. The user explicitly confirms a result before it becomes the transient client discovery point.
- The confirmed client point is used for PostGIS discovery requests and is not persisted in the client profile, CQRS events, or account read model.
- Barberaus is intended for worldwide availability. The current development Nominatim import is Algeria-only solely because of local storage/compute limits. This is an environment choice, not a product or application-model restriction; re-import the development database with a suitable larger/different extract when a task needs additional coverage. Production must provision and maintain Nominatim data for the intended worldwide service footprint. Country hints do not add data that has not been imported.
- B2 should reuse this existing Nominatim/OSM service worldwide for towns/communes or locally equivalent administrative areas. The existing application DTO does not expose OSM object references or polygon geometry. Inspect the Nominatim API version and current development extract to verify suitable objects, their `osm_type`/`osm_id` references, and optional polygon GeoJSON; if the extract lacks them, re-import a suitable one. Design the coverage identity and presentation to handle country-specific administrative levels and naming. Extend the adapter contract only as needed; do not add another geocoder or geographic dataset by default.
- Keep Nominatim separate from the application PostGIS database. If B2 persists selected mobile-coverage boundaries for spatial matching, store the resulting canonical geometry in application PostGIS, with the OSM object reference as source metadata.
- Display required OpenStreetMap attribution wherever OSM-derived place data or map tiles are shown. Keep the Nominatim base URL configurable; the mobile client must not call the provider directly.

The existing onboarding integration covers reverse lookup and autocomplete-style text search. The B2 extension is limited to shop branch location selection and mobile coverage-area resolution; it does not turn the client into a general-purpose geocoding product.

### References

- [Nominatim reverse API documentation](https://nominatim.org/release-docs/latest/api/Reverse/)
- [Nominatim administration and replication](https://nominatim.org/release-docs/latest/admin/Replication/)

## Map rendering — MapLibre GL JS and Stadia Maps vector tiles

**Decision:** use **MapLibre GL JS** as the renderer in the existing Vue 3 application running inside the Tauri Android/iOS WebView. Use vector tiles in Mapbox Vector Tile/OpenMapTiles-compatible format. **Stadia Maps is the initial hosted tile-provider integration target**, but provider endpoints, styles, and credentials remain configuration-driven so a different compatible provider or a self-hosted tile stack can replace it without changing the shop/location domain model.

### Zoom and tile levels

- Stadia's documented OpenMapTiles vector endpoint supplies native tile zoom levels 0–14. Above source zoom 14, MapLibre renders by overzooming the z14 tile; this is not additional source detail and must not cause requests for fictitious z15+ source tiles. Read the source `maxzoom` from the provider's style/TileJSON metadata and do not raise it to the map camera limit.
- For the branch location picker, use a provisional camera `maxZoom: 18` while keeping the source maximum at the provider-reported value (currently 14 for Stadia's documented OpenMapTiles source). Camera zoom and source tile zoom are separate controls. Verify pin placement usability on dense urban and rural locations and supported Android/iOS devices before treating 18 as final.
- Do not assume that increasing camera max zoom improves underlying map detail once the source maximum is reached. Panning into new geographic coverage can still request different z14 tiles.

### Tile-request and credit controls

- Initialize the map only when a user opens a map workflow. Avoid duplicate MapLibre instances, duplicate basemap sources, unnecessary style reloads, and automatic recreation caused by unrelated Vue state changes.
- Reuse the active map instance during the location-selection workflow. Let MapLibre's built-in in-memory tile cache operate; its current default is a dynamically sized cache spanning five zoom levels. Do not lower the cache or add an arbitrary hard cap before measuring memory and request behavior on target devices.
- Allow normal HTTP caching local to the client device and respect the provider's response cache headers. Under Stadia's current terms, client-local cache retention may not exceed the returned HTTP caching headers, or seven days when no such header is returned. Do not create a server-side tile cache, backend tile proxy, shared cache, or custom cache that bypasses provider limits.
- Do not prefetch surrounding map areas or multiple zoom levels. Use one basemap style by default. Keep branch markers and Barberaus coverage overlays in our own API/PostGIS data rather than generating duplicate tile sources.
- Offline map packs and bulk tile downloads are not part of the initial B2 implementation. Revisit only with an explicit offline requirement and a provider-term review; Stadia's current mobile offline exception is limited to 100 MB per device.
- Treat the Stadia account dashboard as the usage source of truth. Keep the default 80% credit-use warning enabled and do not enable paid overage automatically without a separate cost approval. Usage exhaustion can hard-limit tile requests until a new billing cycle or plan change.

### Credentials, attribution, and portability

- Do not commit Stadia API keys or place them in `VITE_*` variables. Mobile/desktop applications need API-key authentication; keys accessible to end users can be extracted. Before production, define per-environment/app keys, secure storage or authenticated delivery, rotation, and usage monitoring. Do not proxy tile requests through Barberaus to hide the key.
- Keep the tile style URL/provider identifier configurable. Keep Nominatim separate: Nominatim resolves place candidates and OSM administrative objects; Stadia serves rendered vector tiles.
- Show visible OpenStreetMap contributor attribution and all additional provider-required notices.
- Verify MapLibre GL JS WebGL2 behavior in the actual Tauri Android and iOS WebViews. Android WebView uses the device's selected system provider, so source compatibility alone is not device verification.

### Official integration references

- [Stadia vector tiles](https://docs.stadiamaps.com/vector/) — MVT/OpenMapTiles compatibility, MapLibre recommendations, and source zoom levels.
- [Stadia service limits](https://docs.stadiamaps.com/limits/) — credit alerts, exhausted-credit behavior, and restrictions.
- [Stadia terms](https://stadiamaps.com/terms-of-service/) — local client-cache limits, no general server-side caching/proxying, and offline exception.
- [Stadia integration security](https://docs.stadiamaps.com/guides/securing-your-integration/) — mobile key storage, API key exposure, rotation, and no-proxy guidance.
- [MapLibre GL JS MapOptions](https://maplibre.org/maplibre-gl-js/docs/API/type-aliases/MapOptions/) — camera maximum and tile-cache controls.
- [Tauri WebView versions](https://tauri.app/reference/webview-versions/) — device-dependent Android WebView runtime.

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
