# ADR-0007 — Worldwide barber mobile coverage areas

- **Status:** Proposed — design review required before implementation
- **Date:** 2026-12-21
- **Scope:** B2 country-neutral mobile-service coverage
- **Related:** ADR-0001 — MapLibre and credit-aware vector tiles; ADR-0004 — Barber profile ownership; ADR-0006 — Barber-to-branch assignments

## Context

Barberaus is intended for worldwide availability. The current location resolver uses a configured self-hosted Nominatim service, but the development import contains only Algeria. The location-selection API currently returns a place label, centroid coordinates and address labels. It does not return an OpenStreetMap object identity or boundary geometry.

The existing `locations` table stores physical points as `GEOGRAPHY(POINT, 4326)` and is used for physical shop branches and the legacy barber-location discovery path. Shop branches now have their own lifecycle and ShopAggregate-owned assignments. Mobile service coverage is a separate barber-owned capability: ending a barber's shop membership must not end their mobile coverage.

A barber must be able to select a named geographic service area, not just a centroid point. A point alone cannot represent the service boundary or answer whether a client point lies inside the advertised coverage.

## Proposed design

### 1. Keep mobile coverage barber-owned

- Mobile coverage belongs to the account-owned BarberProfile, not to a shop, shop membership, branch or manager grant.
- The BarberProfileAggregate should own add/remove coverage commands and events; its relational projection exposes the currently selected areas.
- Ending or leaving a shop must not alter the barber's mobile coverage. Account deletion follows the existing profile/account-deletion policy and is handled in the later lifecycle integration slice.
- Shop branch assignments remain ShopAggregate-owned and are not reused to represent mobile coverage.

### 2. Use an external OSM object identity, not a display label

- Identify an area by its source and source object reference: initially `source = openstreetmap`, `osm_type` and numeric `osm_id`.
- Use only polygonal OSM objects suitable for administrative boundaries (ways or relations) for the initial coverage contract. A node/centroid or a free-text result is not a coverage area.
- Do not use Nominatim's `place_id` as persistent identity. It is an internal Nominatim identifier; Nominatim recommends OSM object references for server-independent identification.
- Names, display labels, country codes and administrative metadata are descriptive attributes, not identity. They may be refreshed or localized without changing the selected area's identity.

### 3. Store shared boundary geometry once

Introduce a shared geographic-area reference table, tentatively `geographic_areas`, containing:

- stable application `area_id`;
- source, OSM object type and OSM object ID, unique together;
- display name, country code and optional classification metadata;
- raw `admin_level` when present (not a universal product hierarchy);
- valid, non-empty `MultiPolygon` geometry in SRID 4326;
- source retrieval/update metadata.

Add a GiST index to the boundary geometry. A separate `barber_mobile_coverage` projection maps `barber_id` to `area_id`, with a unique pair constraint. Geometry is stored once per shared area, not copied into each barber's record or event stream.

Keep `locations.location` as the point geometry for physical addresses and branches. The new area catalogue complements that point table; it must not change the established branch-point contract.

### 4. Resolve geometry server-side after explicit selection

- Extend location suggestions with the OSM object reference and enough category/type metadata to identify administrative-boundary candidates.
- Do not include large polygon payloads in every autocomplete result.
- After the user explicitly selects a suitable candidate, the backend resolves its OSM object reference through the configured Nominatim instance and requests GeoJSON geometry.
- The backend validates the returned object type, boundary classification, coordinate ranges, geometry type, non-empty state and validity before storing it.
- Never accept client-supplied geometry as authoritative. The client submits the selected source object reference; the backend resolves and validates it.
- A result with no stable OSM object reference or no usable polygon remains searchable as a place, but cannot be saved as mobile coverage.

### 5. Preserve country-neutral administrative semantics

- Store country code and the raw OSM classification/admin-level metadata.
- Do not assume that a numeric `admin_level` means the same administrative unit in every country. OSM documents that the mapping varies with national administrative structures.
- The initial UI may show a neutral hierarchy of names and parent labels. Country-specific terminology or level mapping requires explicit, separately reviewed rules; it must not be inferred from an Algeria-only model.
- The application does not hardcode an Algeria country filter. Available countries are an infrastructure/data-coverage question for the configured Nominatim deployment.

### 6. Match client points against stored polygons

- A mobile-coverage match is a point-in-area query against the selected boundary geometry (use an index-aware PostGIS predicate such as `ST_Covers`).
- The client search point remains transient, as required by the existing location-resolution contract.
- This slice adds the data model and authenticated barber-owned coverage lifecycle/read APIs. It does not yet replace the existing barber discovery query.
- Unified discovery later combines eligible active shop-branch locations with mobile-coverage areas and returns each barber once.

### 7. Keep the legacy point-assignment path until discovery is migrated

- `barber_location_assignments` still drives the current nearby-barber SQL query and the existing manual provisioning guide. Do not drop it in the mobile-coverage migration.
- `shop_branch_assignments` is the new authoritative shop staffing lifecycle, but it is not yet wired into public discovery.
- Retire or replace the legacy point-assignment path only as part of the separately tested unified shop/mobile discovery slice. Do not assume a production backfill; development data is disposable, but production compatibility needs an explicit migration plan.

## Implementation sequence

1. Confirm this contract and the allowed Nominatim boundary candidate criteria.
2. Add OSM object identity and geometry resolution to the server-side location resolver.
3. Add the shared geographic-area catalogue and validated polygon persistence.
4. Add BarberProfileAggregate add/remove coverage events, projection and owner-scoped APIs.
5. Add domain, resolver and PostgreSQL/PostGIS tests, including duplicate prevention, invalid/missing polygons, area sharing by multiple barbers, removal and replay/recovery.
6. Document the required Nominatim import/update/capacity strategy separately. An Algeria-only development extract is not evidence of worldwide operational coverage.

## Open verification and product questions

- Confirm which OSM candidates count as service areas in the initial release. The proposal starts with `boundary=administrative` polygon objects; broader place polygons should not be accepted implicitly.
- Decide the maximum number of areas per barber and whether overlapping parent/child areas are allowed. The storage contract does not impose an arbitrary cap until the product rule is settled.
- Define geometry refresh/version policy and production-wide Nominatim data capacity/update operations before claiming global availability.
- Verify ODbL/source attribution and data-retention obligations for stored OSM-derived boundaries.

## Evidence

- [Nominatim Search API](https://nominatim.org/release-docs/latest/api/Search/) — OSM object references and optional polygon output.
- [Nominatim Place Output Formats](https://nominatim.org/release-docs/latest/api/Output/) — OSM object fields and GeoJSON geometry output.
- [OpenStreetMap admin_level key](https://wiki.openstreetmap.org/wiki/Key:admin_level) — administrative levels are country-dependent and only approximately comparable.
- [ADR-0001](ADR-0001-maplibre-and-credit-aware-vector-tiles.md) — map rendering and tile-provider boundary.
- [ADR-0004](ADR-0004-barber-profile-event-sourced-lifecycle.md) — account-owned barber-profile identity.
- [ADR-0006](ADR-0006-barber-to-branch-assignments.md) — shop-owned branch staffing lifecycle.
