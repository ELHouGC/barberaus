# ADR-0001 — MapLibre GL JS and credit-aware vector tiles

- Status: Accepted
- Date: 2026-12-18
- Decision owners: Product owner / engineering

## Context

Barberaus needs interactive maps for physical shop-branch location confirmation and, later, geographic discovery/coverage overlays. The client is Vue 3 inside a Tauri WebView on Android and iOS. The product is intended for worldwide availability. Map rendering must remain independent from geocoding and application-owned geographic data, and recurring tile usage costs must be controlled.

The existing Nominatim service resolves place candidates and administrative objects. It is not a map renderer or tile provider.

## Decision

1. Use **MapLibre GL JS** as the initial renderer in the Vue/Tauri WebView. Use vector tiles compatible with the MapLibre style specification and Mapbox Vector Tile/OpenMapTiles data model.
2. Use **Stadia Maps vector tiles** as the initial hosted-provider integration target. Keep the style URL, provider configuration, and credentials environment-configurable so another compatible provider or a self-hosted tile service can replace it without changing Barberaus shop/location domain models.
3. For Stadia's documented OpenMapTiles vector source, retain its native source maximum at z14. The branch-pin camera may provisionally reach zoom 18 by overzooming z14; camera zoom is not the same as source tile zoom. Use the source maximum reported by the provider style/TileJSON metadata and verify map-pin usability before finalizing the camera limit.
4. Start with MapLibre's default dynamically sized in-memory tile cache (currently five zoom levels). Respect Stadia's permitted cache headers in the device-local HTTP cache. Do not create a server-side tile cache, tile proxy, unrestricted prefetch, or offline tile pack in B2.
5. Load the map on demand, avoid duplicate map/source/style instances, and reuse the active instance during the location-picking flow. Start with a single basemap style.
6. Show required OpenStreetMap contributor and provider attribution. Do not commit provider credentials or put them in Vite-exposed variables. Define mobile credential delivery/storage, rotation, and usage monitoring before production.
7. Enable Stadia credit-use alerts. Keep automated paid overage disabled unless separately approved.

## Alternatives considered

- **Leaflet:** capable of the simple pin-picker use case, but raster-first and a poorer fit for the intended vector styling and geographic overlays. Not selected as the primary renderer.
- **MapLibre Native:** not the initial choice because the current client is a Vue application rendered in a Tauri WebView. Reconsider only if a future native map surface is justified by measured WebView limitations.
- **Self-hosted vector tiles:** preserves control and may become economical at scale, but adds data pipeline, storage, updates, rendering/style hosting, and operational responsibilities. Keep it as a replacement option; do not introduce it before usage and operating costs justify it.
- **Other hosted vector providers:** remain replaceable alternatives; Stadia is the initial integration target, not a permanent domain dependency.

## Consequences

### Benefits

- One vector renderer supports branch pin selection, future polygons, custom styling, labels, and multi-country basemaps.
- Geocoding, geographic persistence, rendering, and tile delivery remain separate concerns.
- Native tile zoom and camera zoom are explicitly separated.
- Local cache behavior and restrained map lifecycle reduce repeat requests without bypassing provider limits.
- A provider can be replaced through configuration and style adaptation rather than schema changes.

### Trade-offs and follow-up work

- MapLibre GL JS requires WebGL2; verify it on actual supported Android/iOS Tauri WebViews. Android WebView is provided by the device/system WebView implementation.
- Validate z18 branch-pin usability in dense urban and rural settings; overzoom does not add source detail beyond z14.
- Confirm Stadia plan, terms, API-key delivery/storage, and per-environment usage configuration before production.
- Measure tile-request counts and memory on target devices before changing MapLibre cache defaults.
- Do not implement offline maps in B2. Revisit only with a defined offline requirement and a fresh provider-terms review.
- Provider cache terms can change; recheck them before production and when changing plans.
- The provider's usage dashboard is the source of truth for credits. Keep alerts active and review consumption during rollout.

## Evidence and references

- Repository: `client/` is the Vue/Tauri WebView application; see `client/AGENTS.md`.
- [Stadia vector tile documentation](https://docs.stadiamaps.com/vector/) — MVT/OpenMapTiles compatibility, MapLibre recommendation, and z0–z14 source levels.
- [Stadia service limits](https://docs.stadiamaps.com/limits/) — 80% credit warning and hard-limit behavior on credit exhaustion.
- [Stadia Terms of Service](https://stadiamaps.com/terms-of-service/) — device-local cache, cache-header/7-day ceiling, no general proxying/server-side cache, and limited offline exception.
- [Stadia integration security](https://docs.stadiamaps.com/guides/securing-your-integration/) — mobile API-key handling and secure storage.
- [MapLibre GL JS MapOptions](https://maplibre.org/maplibre-gl-js/docs/API/type-aliases/MapOptions/) — `maxZoom`, `maxTileCacheZoomLevels`, and `maxTileCacheSize`.
- [Tauri WebView versions](https://tauri.app/reference/webview-versions/) — Android WebView runtime behavior.
