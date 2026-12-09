# Barberaus Roadmap — Pre-M0 Cleanup and First Follow-on Feature

**Status:** Proposed sequence for product-owner review. This is a work plan, not authorization to merge PRs or silently change product requirements.

The immediate objective is to organize and close work already present in the repository. Do not begin M0 as a feature-development milestone, and do not add unrelated functionality, until the cleanup gates below have been completed and verified.

## Platform strategy

- **V1 client application:** Android and iOS.
- **Future barber/shop management system:** desktop and mobile.
- Keep the backend independent of a particular client platform where practical.
- No CI workflow by default; the product owner runs local checks to conserve Actions minutes.
- No PR is merged without explicit product-owner approval.

## Phase A — Pre-M0 cleanup roadmap

This phase closes implementation gaps in features and flows that already exist. It is not a new-feature roadmap.

| Order | Workstream | What must be closed | Exit evidence |
|---|---|---|---|
| A0 | Repository truth and baseline | Review the server-to-client audit; separate main from open PR changes; correct PR #3 stale module references; reproduce the known projection failure; establish actual Cargo test and client build results | Known baseline commit, coherent module tree, exact local check results, no misleading "implemented" labels |
| A1 | Authentication lifecycle | Make signup/verification state recoverable across PostgreSQL and event-store writes; make email-send failure and resend behavior correct; add abuse protection; align client/server validation; make cleanup consistent with event/view state | Signup → verification → login has a tested recovery path and consistent state |
| A2 | Profile restore and avatar lifecycle | Review/adapt PR #2; restore persisted profile after startup/login/account switch; finish avatar restore, re-crop, removal, and retry-save behavior | Persisted profile and avatar are accurate after app restart; local-only actions do not imply server success |
| A3 | Haircut catalog and preferences persistence | Replace the two hardcoded mock catalogs with a database-backed catalog schema; connect API, client and profile hydration; persist exact selected photo IDs plus derived tags through CQRS; make editing/removal semantics real | Catalog is loaded from PostgreSQL; selection writes and reads back exact IDs and semantic tags; no duplicated source of truth |
| A4 | Onboarding lifecycle and client landing | Fix route progression and skip behavior; define resume/complete states; record completion only after approved rules; replace the placeholder landing screen with the minimal existing V1 client destination; remove mock discovery from the V1 path unless separately approved | A new and returning client can enter, pause, resume, complete, and reopen without dead ends |
| A5 | Native and release configuration | Verify Android/iOS camera/gallery/session behavior; fix placeholder API/app identifiers and capability allowlists; review permissions, HTTPS, CORS, cookie policy, data/privacy and backups | Both target platforms have build/device evidence and release configuration is not development-only |
| A6 | Obsolete-code quarantine/cleanup | Search imports/references before removing duplicate legacy onboarding/camera components, unused WebSocket code, empty stores and dormant scaffolding | Active V1 implementation is obvious; dormant/future code is labelled; no required behavior is deleted accidentally |

### A0 baseline rules

- The audited main baseline is ddbe618d06f7d5037f3df4261537a6a803318e9e.
- PR #2 (profile restore), PR #3 (module structure), and PR #4 (audit docs) are separate from main until explicitly merged.
- PR #3's rename from segas to sagas must update every import, including server/src/cqrs.rs, before it is considered safe.
- The root README reports a projection-test failure involving duplicate style values. Reproduce it and record the current complete test summary; do not treat an old README result as current test evidence.
- No local server tests, frontend build, or native platform build are claimed as passed by this roadmap.

### A3 proposed haircut catalog persistence model

The current backend and frontend catalogs are hardcoded mockups. The proposed relational catalog model is:

1. haircut_style_photos — stable text photo key, image asset URL/reference, localized alt text, active state, ordering, timestamps.
2. haircut_style_collections — stable collection key, localized display name, active flag, sort order. Keep gents, ladies, and all as data-driven collections initially, pending a decision on whether all is curated or computed.
3. haircut_style_photo_collections — many-to-many collection membership and per-collection ordering. One photo can appear in more than one collection without duplicate identities.
4. haircut_style_tags and haircut_style_photo_tags — normalized semantic tags associated with each catalog photo.

Catalog seed content must be separate, reviewable data. Existing Unsplash/demo assets are not automatically accepted as production catalog assets.

For user selections, keep the existing CQRS architecture as the write source of truth: introduce a versioned replacement event containing selected photo keys and the derived semantic tag set; project both into user_views. Do not add a second direct-write preference table alongside the event store. Old events/views should deserialize with defaults; old semantic tags must not be reverse-mapped into guessed photo IDs.

Before migration, the owner must confirm:
- whether all is a curated collection or a computed "show all" filter;
- minimum/maximum selection count and whether an empty selection is allowed;
- replacement semantics when users edit selections (replacement is recommended because the UI supports deselection);
- which image assets are approved for the real catalog.

Detailed proposal: [Haircut preferences specification](../product/specs/haircut-preferences.md).

## Phase B — First feature after the cleanup roadmap

Once Phase A is complete and its exit evidence is reviewed, the first new feature should be:

### B1 — Position resolution with Nominatim (reverse geocoding)

The client already obtains latitude/longitude through its native geolocation flow. B1 adds the missing conversion from device coordinates to a human-readable locality/administrative area.

Proposed vertical slice:
1. The user explicitly chooses to use device location; the client obtains WGS84 latitude/longitude.
2. The client calls a Barberaus API endpoint. The server calls a configurable Nominatim base URL through an infrastructure adapter; the mobile client must not call the provider directly.
3. Use Nominatim reverse geocoding and request a structured result such as geocodejson. Convert it to a small Barberaus response: locality/city, district/suburb where available, state/wilaya, country, country code, display label, and source identifier when useful.
4. Present the resolved locality for user confirmation/correction. Nominatim resolves to the nearest suitable indexed OSM object; it is not guaranteed to return the exact address of the supplied coordinate.
5. Decide separately what confirmed location data is persisted to the client profile and at what precision. Do not log precise coordinates.
6. Add caching, request throttling, provider-switchable configuration, attribution, and failure/manual fallback behavior.

The repository currently contains only server/src/infrastructure/nominatim/.env.example, describing a possible self-hosted Algeria OSM import. No active API adapter or app integration was found. Confirm whether that self-hosted instance is available and what its base URL is before implementation.

Do not build client-side autocomplete against the public Nominatim instance. Its official policy caps the whole application at one request per second, requires an identifying User-Agent or Referer and attribution, recommends proxying/caching, and prohibits autocomplete. For a commercial product, a self-hosted or contracted provider is the safer production direction. See the [official Nominatim usage policy](https://operations.osmfoundation.org/policies/nominatim/) and [reverse API manual](https://nominatim.org/release-docs/latest/api/Reverse/).

B1 is position-to-place resolution only. It does not automatically include barber search, discovery, maps, booking, or forward-search autocomplete.

## Later product milestones

These remain outside the cleanup and B1 tasks. They require separate specifications and approval.

| Milestone | Outcome | Status |
|---|---|---|
| B2 | Real barber search and location-aware results | Future; requires search/profile data design |
| B3 | Barber/shop management, services, pricing, hours, availability | Future management-system scope; desktop + mobile target |
| B4 | Booking, cancellation, rescheduling, concurrency rules | Future; detailed domain rules required |
| B5 | Notifications, moderation, support and administration | Future; details pending |

## Progression rule

Do not start B1 until Phase A is closed with evidence. Do not start B2 or later milestones merely because B1 exists. Every phase requires a focused task, cross-layer inspection, tests, exact local verification results, and explicit product-owner approval before merge.
