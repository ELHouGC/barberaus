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

## Map tiles — OpenStreetMap-derived

**Product direction:** branch location selection uses map tiles derived from OpenStreetMap data. The concrete tile host/provider is not selected yet.

- Use a tile endpoint compatible with the chosen client map library and keep the URL/provider configurable so it can be changed without an application release.
- Choose either a hosted OSM-derived tile service whose plan and terms permit the expected production/mobile usage, or a self-hosted tile deployment. Verify availability, usage limits, commercial terms, attribution, caching, and any offline-use restrictions before selecting it.
- Keep visible OpenStreetMap contributor attribution on the map. A provider may require additional attribution.
- Do not assume the community-operated standard raster endpoint (`tile.openstreetmap.org`) is a production SLA-backed tile service. Its official policy is best-effort, requires visible attribution and cache compliance, and prohibits bulk tile downloads/offline prefetch. See the [OSMF Tile Usage Policy](https://operations.osmfoundation.org/policies/tiles/) and [Switch2OSM provider guidance](https://switch2osm.org/providers/).
- The tile provider is separate from Nominatim: Nominatim resolves place candidates; the tile service renders the map.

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
