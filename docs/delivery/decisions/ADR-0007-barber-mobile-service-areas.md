# ADR-0007 — Barber mobile service areas

- **Status:** Proposed — product scope is established; technical contract is proposed for implementation review
- **Date:** 2026-12-21
- **Scope:** B2 barber-owned mobile/home-visit work arrangement
- **Related:** ADR-0001 — MapLibre and credit-aware vector tiles; ADR-0004 — Barber profile ownership and event-sourced lifecycle; ADR-0006 — Barber-to-branch assignments

## Context

Barberaus is intended to operate across countries. That is application and platform scope: location search, geocoding, maps and domain behavior must not be hardcoded for Algeria. It does **not** mean an individual barber is available worldwide.

The product roadmap already defines the intended mobile/home-visit offer: a barber opts into travelling to customers and selects the towns, communes or equivalent local administrative areas they actually serve. The selected areas are country-neutral; local administrative names and hierarchy differ between countries.

The existing discovery query only uses `barber_location_assignments` joined to physical point locations. It returns a barber when one of those points falls within the client's transient search radius. That relation is a legacy location scaffold; it does not model a barber's home-visit service area.

The current Nominatim adapter returns a display label, centroid and address hierarchy, but discards the OSM object identity and feature classification needed to identify a selected area reliably. The search API can return OSM object references, and the lookup API can resolve an object by its OSM reference. Nominatim can return polygon geometry on request. The numeric OSM `admin_level` is not a universal semantic level across countries.

## Confirmed product rules

1. **Local mobile service is optional and barber-owned.** A barber may offer shop-based services, mobile/home-visit services, or both. A mobile-only barber does not need a shop.
2. **Coverage is selected by locality.** A barber selects one or more towns, communes or the corresponding local administrative areas used in that country. It is not a worldwide flag and is not inferred from the barber's home address.
3. **A customer location is matched against coverage.** A mobile barber is eligible when the customer's explicitly selected search point is inside one of the barber's active service areas.
4. **The customer's point remains transient.** The client's search coordinates and eventual home-visit destination are not stored as public work-arrangement data. A booking destination belongs to the later B5 reservation workflow.
5. **Shop and mobile arrangements coexist independently.** Joining/leaving a shop, ending a branch assignment, closing a shop or changing a branch does not create, remove or alter the barber's own mobile service areas.
6. **No false precision.** A settlement point/centroid without a usable area boundary is not silently converted into a service area or an invented radius.
7. **The customer's current search radius is a separate control.** The existing 3/5/10/25 km radius is a discovery filter around the customer's chosen point for physical shop branches. It is not the barber's travel radius and must not be used as a substitute for a selected service area.

## Proposed technical contract

### 1. Stable area identity and server-side resolution

- Use the selected OSM object identity: `osm_type` plus `osm_id`, scoped by source (`openstreetmap`). Do not persist Nominatim's internal `place_id` as the durable identity.
- Extend location suggestions with OSM type/ID and feature classification. These are optional for general place suggestions; only suitable area candidates can be saved as mobile coverage.
- After explicit selection, the backend resolves the selected OSM object through the configured Nominatim lookup endpoint and requests its GeoJSON geometry. Do not send or trust client-supplied polygons.
- Accept only named local administrative-area objects with a usable, valid polygon/multipolygon boundary for the initial implementation. A search result that is only a node or centroid remains useful for ordinary place search but cannot be saved as an area.
- Keep the raw OSM `admin_level` and relevant classification as metadata. Do not map a numeric level to a global "town/commune" meaning. Country-specific interpretation must be explicit and data-driven, not an Algeria-only constant.
- If the configured Nominatim dataset has no suitable boundary for a selected locality, return a clear unsupported-area result. Do not silently approximate it with a circle or centroid buffer.

### 2. Shared geographic-area catalogue

Introduce a shared geographic-area catalogue (proposed table: `geographic_areas`) with:

- stable application `area_id`;
- source, OSM object type and OSM object ID, unique together;
- canonical display name, country code and optional parent/display metadata;
- raw OSM feature class/type and `admin_level` metadata where available;
- valid, non-empty PostGIS `geometry(MultiPolygon, 4326)`;
- source retrieval and last-refresh metadata.

Create a GiST index over the polygon geometry. Normalize valid Polygon results to MultiPolygon. Store each shared boundary once, regardless of how many barbers select it. Keep `locations.location` as the existing physical-point contract for shop branches; do not overload it with area geometry.

### 3. Barber-owned selected areas

- Keep mobile service-area ownership separate from `ShopAggregate`: shop memberships and branch assignments remain shop-scoped; the mobile offer belongs to the barber.
- Proposed write boundary: extend the existing `BarberProfileAggregate` with an idempotent set of selected mobile-service-area IDs, because these are account-owned barber capabilities and the profile already owns the public barber identity/listing state. Do not duplicate shop membership or branch assignment events there.
- Project the selected IDs into a normalized relation (proposed: `barber_mobile_service_areas`) referencing `barber_profiles` and `geographic_areas`. Aggregate events retain the selected area IDs and audit history; the polygon catalogue remains shared infrastructure data.
- An empty selected-area set means the barber is not offering mobile service. A non-empty set makes the mobile work arrangement eligible, subject to the barber profile being listed.
- Multiple and overlapping selected areas are allowed. Duplicate IDs in one update are rejected or normalized before the command; discovery must still return the barber once.

### 4. Unified discovery

The later unified query combines two independent paths:

- **Shop path:** listed profile + published/visible shop + confirmed active branch + active membership + approved active branch assignment; physical branch point must satisfy the customer's requested search radius.
- **Mobile path:** listed profile + active selected service area whose polygon covers the customer's transient point. The customer's shop-search radius is not a proxy for barber travel distance and does not determine mobile eligibility.
- Return one result per `barber_id`, with the matching work-arrangement context (shop/branch and/or mobile service area). A barber who qualifies through both paths is deduplicated, not hidden or repeated.
- Do not report a fabricated distance for a mobile-only barber. The response contract must distinguish branch distance from "serves this area"; mobile eligibility is a point-in-area match, not distance to a barber's private home.

Only as part of this cutover should the legacy `barber_location_assignments` query path be retired. Do not remove the table before the new shop/mobile discovery query is implemented and tested. Development data is disposable, but no production backfill or silent migration may be assumed.

### 5. Global application support and data operations

- The domain and API contracts remain country-neutral. Do not hardcode Algeria, a specific country code, or a universal administrative-level number.
- The current Algeria-only development import is a local storage/compute constraint. It does not redefine product scope. Production Nominatim data must cover the countries in which Barberaus is launched and be maintained at a scale appropriate to expected usage.
- Use the existing self-hosted Nominatim/OSM integration; do not add another geocoder or area dataset unless testing proves the chosen source insufficient.
- Display required OpenStreetMap attribution and review ODbL obligations for stored/re-distributed OSM-derived geometry before production.

## Implementation sequence

1. **Preparatory implementation verified at `44b9a66`:** Nominatim location suggestions expose optional OSM object identity and feature metadata. The user reported the focused mapping test and full Cargo suite (**133 passed, 0 failed, 2 ignored**) plus the client production build passing. General location suggestions remain usable when these fields are absent.
2. **Selected-boundary resolver implemented and locally verified:** call Nominatim lookup with the selected OSM way/relation reference, request address details, extra tags and GeoJSON polygon output, and accept only matching administrative boundary Polygon/MultiPolygon results. Mapper tests cover exact identity matching, nodes, non-administrative objects and absent/empty/non-polygon geometry; application-service tests cover unresolved matches and unavailable Nominatim. At code HEAD `a50fe0fbeff147d8d99af6d8f088f9f74d5da63c`, the three focused resolver tests passed and the full Cargo suite reported **138 passed, 0 failed, 2 ignored**. The subsequent geographic-area catalogue and PostGIS repository implement the required topology, dimensionality, non-empty geometry, SRID and coordinate-bound validation before persistence.
3. **Shared catalogue and relation schema/repository implemented and locally verified:** migration `20261221150000_b2_geographic_areas.sql` creates the shared `geographic_areas` catalogue with a canonical `(source, osm_type, osm_id)` identity, WGS84 MultiPolygon storage, validity/dimensionality/area/bounds constraints and GiST index. It also creates the separate current-selection relation `barber_mobile_service_areas`; shop membership and branch assignment tables are untouched. `PgGeographicAreaRepository` converts Polygon to MultiPolygon and uses PostGIS to validate topology, dimensions and WGS84 coordinate bounds before idempotent upsert. The application service derives a stable UUIDv5 from OSM identity. The five focused service unit tests passed; the full `cargo test` suite reported **143 passed, 0 failed, 3 ignored** (146 total), and the dedicated ignored PostgreSQL/PostGIS E2E reported **1 passed, 0 failed**, as user-verified on branch HEAD `267df8913ad1f27a42ff0e2d00976c9ecc79529e`. The first E2E run exposed the `ST_NDims` SQL `INT2`/Rust `i32` decoding mismatch; commit `6fe11e8` corrected the decoder to `i16` before the successful rerun.
4. **BarberProfile-owned set event and projection implemented and locally verified:** `SetMobileServiceAreas` replaces the selected area-ID set; IDs are canonicalized, duplicate/nil IDs are rejected, repeated identical sets emit no event, and an empty set disables the mobile offer. `MobileServiceAreasSet` projects the profile timestamp, complete `barber_mobile_service_areas` relation and audit event in one transaction. Three aggregate tests and the extended BarberProfile/PostgreSQL E2E cover validation, idempotency, clearing and audit history. User-reported verification at code HEAD `46a8a3536b486e3238b82d1215d2fa2379ec9171`: focused mobile-service tests **11 passed, 0 failed**; BarberProfile/PostgreSQL E2E **1 passed, 0 failed**; full `cargo test` **147 passed, 0 failed, 3 ignored**. The exact formatting-only changes required by `cargo fmt --check` were committed in `6b906fa1` and `9dc45731`; a formatting recheck on the latest HEAD remains to be reported.
5. **Owner-scoped list/replace API implemented and locally verified.** Adds authenticated `GET` and `PUT /api/v1/me/barber-profile/mobile-service-areas`. The request contains only selected `osm_type`/`osm_id` identities for ways/relations; the server resolves each boundary through configured Nominatim, validates/upserts it through PostGIS, then appends the BarberProfile set event and projects the complete selection. An empty `areas` array clears mobile coverage. Reads are scoped through the authenticated account's owned BarberProfile. DTO tests cover invalid object types/IDs, duplicates and clearing; unsupported or unresolved non-administrative objects return a field validation violation. Route tests cover unauthenticated GET/PUT. The extended PostgreSQL E2E exercises list/replace/clear, profile-owner isolation, shared OSM boundaries across barbers, overlapping polygons, point-in-polygon coverage, idempotency and recovery after a failed MobileServiceAreasSet projection. The user reported the dedicated BarberProfile/PostgreSQL E2E **1 passed, 0 failed**; the latest full `cargo test` result on code/test HEAD `5049c55` is **153 passed, 0 failed, 4 ignored**.
6. **Unified shop/mobile discovery implemented and locally verified.** The existing `POST /api/v1/me/barbers/search` query has two independent eligibility paths. The shop path requires a listed profile, a published and publicly visible shop, an active branch, an active membership, an active assignment to that branch, and the branch point inside the customer's requested radius. The mobile path requires a listed profile and a selected administrative polygon that covers the transient search point; the customer's branch radius is not applied to this path. The repository limits 100 distinct barbers before materializing all their eligible work arrangements, so a barber qualifying through both paths is returned once with both contexts. Shop arrangements include shop/branch identity and branch distance; mobile arrangements include area identity/name/country. Mobile-only results have a null top-level branch distance, never a fabricated distance. The legacy `barber_location_assignments` relation is no longer used by discovery but is retained in the schema; no table drop or data migration is claimed. A dedicated ignored PostgreSQL/PostGIS E2E seeds dual-arrangement, mobile-only, radius-excluded, draft, hidden, deactivated-branch, terminated-membership and unlisted-profile cases. The user ran `unified_discovery_returns_eligible_shop_and_mobile_arrangements_once` and reported **1 passed, 0 failed** on code/test HEAD `5049c55`. The full default suite separately reports **153 passed, 0 failed, 4 ignored**.
7. Document production Nominatim import/update/capacity and OSM attribution before claiming production-wide geographic data coverage.

## Open implementation checks

- Verify which local administrative-area objects and boundary tags are actually present in representative Nominatim imports from more than one country; do not infer global completeness from the Algeria development extract.
- Decide whether a product-level maximum number of selected areas is needed. Do not invent a plan limit in the backend.
- Define geometry refresh behavior when an OSM object changes, disappears or is split/merged.
- Complete the B2 frontend presentation of the returned work-arrangement contexts. In particular, mobile-only results have no meaningful branch distance; the API now represents that as null.

## Evidence and references

- [Product roadmap — B2 scope](../roadmap.md) — towns/communes or local administrative equivalents are the agreed coverage model.
- [Nominatim Search API](https://nominatim.org/release-docs/latest/api/Search/) — OSM object references and optional polygon output.
- [Nominatim Lookup API](https://nominatim.org/release-docs/latest/api/Lookup/) — resolving N/W/R OSM object references.
- [Nominatim Place Output Formats](https://nominatim.org/release-docs/latest/api/Output/) — GeoJSON and polygon output.
- [OpenStreetMap admin_level](https://wiki.openstreetmap.org/wiki/Key:admin_level) — administrative levels vary with country-specific structures.
- [ADR-0001](ADR-0001-maplibre-and-credit-aware-vector-tiles.md) — map rendering and tile-provider boundary.
- [ADR-0004](ADR-0004-barber-profile-event-sourced-lifecycle.md) — account-owned barber-profile identity.
- [ADR-0006](ADR-0006-barber-to-branch-assignments.md) — shop-owned branch staffing lifecycle.
