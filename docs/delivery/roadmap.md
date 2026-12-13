# Barberaus Roadmap — Complete the Client Onboarding Journey

**Status:** Product-owner-aligned roadmap. These phases are the agreed order of work; implementation and verification remain separate from this documentation update.

## Objective

Finish the V1 client onboarding experience end to end — not merely the current screens.

A client must be able to create and verify an account, restore their profile, set up an optional avatar, express haircut preferences through semantic tags, resolve and confirm their location, receive suggestions from **real barber profiles**, and reach a durable completed state. The first barber records will be populated manually through controlled data operations. This prepares the canonical data model for later barber self-onboarding without building those future workflows now.

“100% onboarding” does **not** mean building the future barber/shop management system, booking, payments, live availability, or a full social feed.

## Platform and delivery rules

- **V1 client application:** Android and iOS.
- **Future barber/shop management system:** desktop and mobile; detailed boundaries and workflows remain future design work.
- Keep the backend independent of the mobile client where practical.
- No GitHub Actions CI workflow by default; local checks are preferred to conserve Actions minutes.
- No PR is merged without explicit product-owner approval.
- Inspect the real repository and current contracts before each implementation task. Report implementation separately from verified behavior.

## Phase A — Onboarding completion roadmap

These phases close existing user journeys and the missing pieces required to make onboarding real. A4 includes the two integrations needed to complete the actual onboarding experience: local Nominatim place resolution and suggestions backed by real, manually populated barber profiles. The client's current position is deliberately transient and is never stored in the profile.

| Order | Workstream | What must be closed | Exit evidence |
|---|---|---|---|
| A0 | Repository truth and baseline | Review this audit and open PRs separately from main; reconcile PR #3 module rename and all imports; reproduce the known projection failure; capture current Cargo tests and client build | Known baseline, coherent module tree, exact local check results, no inaccurate completion claims |
| A1 | Authentication lifecycle | Make signup/verification recoverable across PostgreSQL and event-store writes; correct email-send/resend behavior; add abuse protection; align client/server validation; make cleanup/reconciliation consistent | Signup → verification → login works with recoverable failures and consistent account state |
| A2 | Profile restore and avatar lifecycle | Review/adapt PR #2; restore profile after startup/login/account switch; finish avatar read, re-crop, removal and retry behavior; preserve honest save/error states | Profile and avatar survive restart; no local-only action is presented as persisted |
| A3 | Haircut catalog and semantic preferences | Replace duplicate hardcoded mock catalogs with the accepted PostgreSQL catalog schema; associate illustrative photos with normalized semantic tags; connect catalog loading and preference save/restore; keep the current CQRS preference event unchanged | Catalog is database-backed; chosen examples resolve to semantic tags; the existing event persists tags only; tags restore after restart |
| A4 | Location, real barber suggestions and onboarding completion | Integrate local Nominatim reverse/text search; require explicit confirmation of a geocoded area; on each discovery entry start without a selected client point; query manually provisioned barber profiles through PostGIS using the transient confirmed point and radius; connect one-time onboarding progression and durable completion without persisting the client's position | A first-time user can select an area and see genuine nearby barber profiles rather than demo cards. The selected position is used only for the active discovery session and is requested again on a later app entry. Skipping/closing the one-time flow leads to home on the next launch. |
| A5 | Native and release configuration | Verify Android/iOS camera, gallery, permissions, session and location behavior; fix placeholder API/app identifiers and capability allowlists; review HTTPS, CORS, cookie policy, privacy and backup configuration | Both target platforms have build/device evidence and release configuration is not development-only |
| A6 | Obsolete-code quarantine and cleanup | Search imports/references before removing duplicate legacy onboarding/camera components, unused WebSocket code, empty stores and dormant scaffolding | Active V1 paths are clear; dormant/future code is labelled; no required behavior is removed accidentally |

### Current progress — 2026-12-13

- **A1:** PR #7 (resend verification) and PR #8 (R1–R5 transactional recovery) are merged. The R1–R5 branch previously passed 54 server tests, the client production build, the outbox migration, and one injected PostgreSQL failure/retry scenario. The final A2 stack was confirmed by the user with `cargo check` and `npm run build`; the full restart/lease/concurrency, projection-replay, and client E2E acceptance checks remain deferred.
- **A2:** PR #9 is merged. The onboarding UI remains a simple replace/remove flow. New uploads receive distinct asset IDs and saved rows; replacing deselects but retains the previous photo. Re-cropping reuses the same asset; only explicit removal creates a deletion outbox job. The worker validates and destroys only the marked saved asset, with retries and advisory locking. The user confirmed `cargo check` and `npm run build` on the final stacked branch. A clean development database reset/migration run, full `cargo test`, and final E2E remain pending. Cloudinary backups may retain assets when enabled, while CDN invalidation remains eventually consistent.
- **A3:** PR #10 (PostgreSQL-backed haircut catalog and semantic preference integration) is merged. The user confirmed the corrected migration and exercised the onboarding flow through Style DNA. A complete clean-database migration and full Cargo/client verification record is still outstanding; seeded Unsplash assets still need a production licensing/asset review.
- **A4.1 reverse lookup:** PR #13 is merged. The authenticated backend endpoint resolves GPS coordinates through configured local Nominatim; the user explicitly confirms the proposed area before it enters transient onboarding state.
- **A4.1 location resolution:** PR #13 (reverse lookup) and PR #15 (authenticated text search and inline UX) are merged. PR #16's Android Kotlin serialization correction is also merged. Users can request GPS reverse lookup or type a place, select a Nominatim suggestion, and explicitly confirm the result. Free text remains coordinate-free. The existing native permission and Location Services recovery behavior remains in place. Fresh full builds/device verification are still required for this integrated baseline.
- **A4.2 nearby barber discovery:** Implementation is in progress on `feat/postgis-barber-discovery`. It introduces a canonical public barber profile with optional account linkage, reuses the existing PostGIS location and branch-assignment tables, adds an authenticated radius-search API, removes the static demo dataset, and connects the discovery UI to confirmed transient coordinates. No barber records have been seeded because the repository owner has not provided verified public profile/location data. The migration/API/client build and real PostGIS query still require local verification.
- The client's position and radius are deliberately not persisted. Every discovery screen entry starts without a selected point and requires a fresh explicit area confirmation. Photon is not part of this milestone; Nominatim stays unchanged.
- Do not mark A1–A4 complete until their corresponding acceptance checks have been run and reviewed. No PR is merged without explicit approval.

### A0 — Baseline rules

- The original source audit snapshot was main at ddbe618d06f7d5037f3df4261537a6a803318e9e. The current post-A2 main baseline is 20add5eb31bac1098ba93906dd12296455f8a562. The current main now includes PR #3 (module structure, merged as a5337d5c0099c7f599b9064132f910018e11210b) and PR #2 (profile read/restore, merged as eb8099e7692f328d002b37ae44fcf59c85b42a67).
- PR #3's segas → sagas rename and the cqrs.rs import correction are now in main. Recheck the complete module references against the merged source.
- PR #4 (audit and onboarding roadmap) is merged as cf095c315230fbbb468b4ecb9aeeab40a47acbda; it changed documentation only.
- Reproduce the README-reported duplicate-style projection failure; record the complete current test result rather than relying on a historical README note.
- Run cd server && cargo test and cd client && npm run build in the developer environment and capture exact summaries. No result is assumed by this roadmap.
- Verify the existing Nominatim Compose service health and that the imported Algeria dataset responds to a representative reverse lookup.

### A3 — Accepted haircut catalog design and preference semantics

The backend and frontend catalogs are currently separate hardcoded mockups. The accepted database design is:

1. haircut_style_photos — stable photo key, image URL/reference, localized alt text, active state, default order and timestamps.
2. haircut_style_collections — stable collection key, localized title, active state and order. Keep the current Gents, Ladies and All collections as catalog data until the meaning of All is deliberately refined.
3. haircut_style_photo_collections — many-to-many collection membership with per-collection ordering.
4. haircut_style_tags and haircut_style_photo_tags — normalized semantic tags and the many-to-many mapping from each illustrative photo to its meaning.

**The photos are illustrative examples, not the user's durable preference. The semantic tags are what matter.**

When the user selects example photos, the client submits their catalog keys to the API. The backend resolves those keys through the database catalog, unions/deduplicates their semantic tags, and executes the existing CQRS preference command. Keep the current StylePreferencesUpdated event payload and behavior unchanged: it persists semantic selected_styles, not selected photo IDs. Do not add a replacement event, selected-photo-ID field to the aggregate/projection, or a second relational user-preference write table as part of A3.

The client may keep selected photo keys in transient onboarding state before saving. On restore, load the durable semantic tags. Do not reverse-map tags to arbitrary photos or pretend the exact previously tapped illustrations can be restored. Editing/removing already-persisted tags is a separate domain decision; do not silently change the existing append-event semantics.

Catalog seed data is separate, reviewable data. Demo image URLs are not automatically approved as production assets.

Detailed contract: [Haircut catalog and semantic preferences](../product/specs/haircut-preferences.md).

### A4 — Location and barber suggestions

#### Nominatim reverse lookup

A self-hosted Nominatim service is already defined in server/docker-compose.yml:

- Image: mediagis/nominatim:5.3.
- Container port: 8080, bound on the host as 127.0.0.1:8081.
- Health check: GET /status.
- Persistent data volume: nominatim_data.
- Runtime environment file: server/src/infrastructure/nominatim/.env (the committed .env.example documents the import configuration).
- The example imports the Algeria Geofabrik PBF with IMPORT_STYLE=address, two import threads and UPDATE_MODE=none.

A4.1 adds the first application integration through an authenticated `POST /api/v1/me/location/reverse` endpoint and a configured `NOMINATIM_BASE_URL`. Use http://127.0.0.1:8081 when the API runs on the host, or http://nominatim:8080 when the API runs in the same Compose network. Do not hardcode either value in application code.

The client obtains coordinates only after the user explicitly requests device location. The backend calls the configured local Nominatim reverse endpoint and maps its response into a small Barberaus location DTO. The client presents the locality/administrative area for explicit confirmation; only then does it update the transient onboarding store.

For users who decline geolocation, the location sheet provides debounced text search through an authenticated Barberaus endpoint backed by the same local Nominatim instance. A selected result supplies a place label and returned centroid coordinates, but remains pending until explicit confirmation. The free-text fallback remains text-only and clears old coordinates.

When the API is deployed behind a trusted Cloudflare edge, it may use the `CF-IPCountry` header as a country hint to search that country first; if there are no matches, it retries without a country restriction. Enable this only when direct-origin access is blocked. Nominatim's `countrycodes` option is a hard filter, so the unfiltered fallback is required. Do not accept a country code from the client as trusted network metadata.

The client point and radius are request-scoped discovery inputs only. Do not add a profile/event/read-model field or client-location table for them. Avoid logging precise coordinates or typed place queries. Show OpenStreetMap attribution. No public Nominatim dependency is used.

The current development import contains Algeria only. Global launch coverage needs an explicit worldwide Nominatim data/deployment and update strategy; country detection only optimizes selection within available coverage.

#### Real barber profile suggestions

- Replace demoBarbers and all fabricated distances, ratings, services and availability with records backed by the canonical database/profile model.
- For the initial release, barber records are provisioned manually through controlled seeds or data operations. Do not build barber self-registration, a barber management UI, or shop onboarding now.
- Manual records must use the same canonical identity, profile and location structures that the later barber onboarding workflow will populate. Avoid a temporary demo-only data model.
- Inspect and reuse the existing PostGIS locations and barber_location_assignments structures where appropriate; extend them only where the actual public barber-card/profile fields require it.
- Add an appropriately scoped API query for real barber suggestions using the confirmed client location and search radius. Use real persisted location data for distance filtering. Semantic client tags may be used as a matching signal only where corresponding barber specialty/tag data is actually stored.
- Display only facts present in the barber records. Do not invent ratings, reviews, services, prices, opening hours or live availability. A missing fact should be omitted or shown as unavailable, not fabricated.
- Follow controls are not shown in the current discovery slice because the existing command is not wired to the new canonical directory identity and lacks durable unfollow semantics. Treat follow/unfollow as a separate future task if it remains in the agreed V1 scope.

#### Onboarding lifecycle and completion

- Make every step's Next/Skip action and route destination valid; no onboarding-barbers placeholder route.
- Keep optional steps skippable according to documented product rules, while required data has explicit validation and recovery.
- Do not persist the confirmed client location or radius. Clear the prior discovery point whenever the discovery screen is entered; persist only the separately agreed onboarding-completion state.
- Do not restore an incomplete onboarding step or resume onboarding after restart. After the flow is skipped or the app is closed, the next launch goes directly to home; the user is not sent back through onboarding. Profile facts explicitly saved before exit remain independently durable. Re-entry requires a separately designed profile-edit/re-onboarding flow.
- Replace the placeholder client landing screen with the minimal agreed V1 destination after completion. This is not authorization to build a complete content feed.
- Provide a useful empty state when no manually provisioned barbers match the confirmed area; allow location/radius correction instead of showing fake results.

### A4 completion acceptance

- GPS permission and retrieval work on target devices; the backend successfully resolves coordinates through the local Nominatim service.
- The user can confirm a geocoded locality and the app uses that point with the current radius for the live nearby-barber request. The point is not persisted or restored; the next discovery entry starts fresh.
- The suggestions API returns only real manually provisioned barber profiles whose stored locations satisfy the search criteria.
- No demo barber data, fake ratings/distances/availability or local-only follow success remains in the onboarding path.
- A first-time user enters onboarding once after verification. Skipping or closing the app exits the one-time flow; subsequent launches go directly to home and never resume onboarding. Completing onboarding also leads to home. Explicitly saved profile facts remain persisted.
- Completion leads to the V1 client landing destination.

## Later scope — after onboarding is complete

These are future capabilities, not part of this onboarding-completion roadmap:

| Future workstream | Outcome | Boundary |
|---|---|---|
| Barber onboarding | Barber account/profile self-registration, verification, review and publication | Must populate the same canonical profile/location model created for manual records |
| Shop management | Services, pricing, working hours, staff and multiple locations | Future barber/shop management system; desktop + mobile |
| Booking | Availability, booking, cancellation, rescheduling and concurrency | Separate domain specification |
| Engagement | Notifications, moderation, support and administration | Separate scope |
| Client feed expansion | Rich content and social/discovery feed | Not required to close onboarding |

## Progression and review rules

Work one phase/task at a time. Inspect the actual code and contracts first, implement the smallest complete vertical slice, add production-path tests, and record exact local verification results. Do not mark a phase complete based only on source code being present. Do not add CI workflows or merge a PR without explicit product-owner approval.
