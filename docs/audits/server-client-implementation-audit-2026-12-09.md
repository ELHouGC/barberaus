# Barberaus — Server-to-Client Implementation Audit

**Audit date:** 2026-12-09; follow-up PR reconciliation: 2026-12-10  
**Repository:** `ELHouGC/barberaus`  
**Audited baseline:** `main` at `ddbe618d06f7d5037f3df4261537a6a803318e9e`  
**Purpose:** Establish what exists, what is connected, what is persisted, what is mocked, and what must be closed before any new product capability is added.

> This is a source-code audit, not a test/build/device-verification report. No Cargo, npm, Android, iOS, PostgreSQL, Redis, or Cloudinary runtime checks were executed for this audit. A code path being present does not mean it has been verified in execution.

> **Follow-up after the audited snapshot:** PR #3 was reviewed, its stale saga import was corrected, and it was merged to main as `a5337d5c0099c7f599b9064132f910018e11210b`. PR #2 was then merged as `eb8099e7692f328d002b37ae44fcf59c85b42a67`. The profile read/restore path and corrected module layout are now present on main. Cargo tests, client build, authenticated integration checks and native/device checks remain unverified.

## 1. Executive finding

Barberaus has useful foundations, but the V1 client experience is not yet a connected, persistent product flow.

The strongest connected paths are the authentication happy path and the first-time avatar upload. The backend also contains a style-photo catalog and a style-preferences write endpoint, but the active client does not consume those style APIs. The current catalog is hardcoded on both sides. The preference event stores semantic tags only; this is the intended product contract because the haircut photos are illustrative. The current discovery screen is demo data. Location is read locally but is not resolved to a locality or persisted. Onboarding has no working completion path, and the authenticated home screen is a placeholder. The repository already defines a local Nominatim service in server/docker-compose.yml, but the application does not yet call it.

**No complete V1 onboarding/profile capability should be considered release-complete from source inspection alone.** Several narrow pieces are implemented; the user journeys that combine them still have gaps.

## 2. Classification rules

| Classification | Meaning |
|---|---|
| **Integrated happy path** | The active client calls the real backend/provider and the expected successful path is present. It may still have recovery, security, persistence, or lifecycle gaps. |
| **Partial** | Some layers exist, but the full journey or important states are not connected. |
| **Not integrated** | A backend route/service or client component exists, but the active client/server path does not connect them. |
| **Mocked** | Display or behavior is driven by static sample data, local-only state, or placeholder content. |
| **Persisted** | A write path exists to PostgreSQL/event store, Redis, or an external asset provider. This does not imply the active UI calls it. |
| **Needs refinement** | A real path exists but has correctness, consistency, security, error-handling, or recovery issues. |
| **Unverified** | Code exists, but tests, builds, or real device/provider behavior have not been demonstrated. |
| **Missing** | No functioning implementation was found in the audited baseline. |

“Implemented” is not interchangeable with “integrated”, and “integrated” is not interchangeable with “verified”.

## 3. Capability matrix: server → API → client → storage

| Capability | Server/API state | Active client state | Storage reality | Audit result |
|---|---|---|---|---|
| Signup | `POST /api/v1/auth/signup`; credentials row plus account registration event; verification record/email prepared | Signup form calls the API and routes to verification on success | Credentials and verification in PostgreSQL; identity facts in event stream/view | **Integrated happy path; needs refinement** |
| Email verification | Verify endpoint activates relational account then emits account event; event saga initializes client profile | Six-digit verification screen is connected; resend API wrapper exists but no resend control | Verification hash/expiry/used state in PostgreSQL; account and profile events in CQRS | **Partial; recovery gaps** |
| Resend verification | Endpoint and service exist; valid unexpired pending code results in no resend | No visible resend action | Verification state in PostgreSQL | **Not integrated into UX; needs refinement** |
| Login | Login checks credentials/account state and opens a Redis-backed session | Login form calls API; unverified account redirects to verification | Credentials in PostgreSQL; session in Redis; access token held in memory | **Integrated happy path; needs refinement** |
| Session refresh/logout | Refresh rotates Redis token; logout blacklists access-token JTI and deletes supplied refresh token | Startup refresh and one-retry-on-401 logic exist; logout clears client state | Redis is the real refresh-session store; SQL `refresh_tokens` table is not used by this flow | **Integrated; security/concurrency refinement needed** |
| Profile initialization | Email-verification saga dispatches `InitializeProfile` | Client assumes onboarding can proceed after verification | Client profile event and JSONB view | **Partial; saga failure can strand an account** |
| Profile read/restore | No profile GET route on audited `main` | No profile hydration in audited `main` | View data exists, but the active client does not read it | **Missing on main**; see PR #2 separately |
| Avatar first upload | Signed Cloudinary upload parameters; URL ownership/host validation; avatar command/event/view | Gallery/camera → crop → Cloudinary upload → API save is wired | Image asset in Cloudinary; URL and crop metadata in event/view | **Integrated happy path; partial lifecycle** |
| Avatar read/restore | Persisted URL/crop are in the view, but main has no profile read API | No reload/hydration on main | Data is persisted but not fetched by the active client | **Not integrated on main** |
| Avatar re-crop/remove/retry | No delete-avatar command/API; update API saves URL and crop metadata | Re-cropping a saved avatar changes local preview/coordinates only; remove is local; retry-save helper is not exposed through the active view | Existing stored asset/metadata remain unchanged for those local-only actions | **Partial; visible actions can imply a save that does not happen** |
| Haircut catalog | GET /api/v1/style-photos is backed by hardcoded Rust constants | Active style screen has a second hardcoded catalog and does not call the route; IDs drift | No PostgreSQL catalog exists; the future catalog schema is accepted, and catalog photos will map to semantic tags | **Mockup on both sides; database catalog is A3** |
| Haircut preference save | Protected PUT route resolves selected photo IDs through hardcoded catalog constants, then executes the existing append command | Active style screen only updates Pinia state; it does not call GET or PUT | Existing CQRS event/projection persist semantic tags only; photo IDs are intentionally transient; catalog records are not stored in PostgreSQL | **Partial backend prototype; client not integrated; event contract stays unchanged** |
| Haircut preference restore | View stores semantic tags only | Active UI currently holds selected photo IDs in memory | Semantic tags are the intended durable preference; exact photo-card restoration is not required and must not be fabricated | **Preference read path/client hydration still needs integration** |
| Location permission/GPS | Native geolocation plugin is configured; no client-profile location write API | Active discovery screen can request coordinates and manually enter city | Coordinates/city/radius remain in Pinia memory; PostGIS schema is not wired to these actions | **Partial local capability; not persisted** |
| Barber discovery | No registered barber search/list API; no functional Barber aggregate/profile creation path | Active discovery screen filters four static demo profiles | Demo data and filters are local only | **Mocked** |
| Follow/unfollow | Follow application method/command exists, but no route is registered; no unfollow command | UI toggles demo barber IDs in Pinia | Local state only in the active flow; no reachable backend persistence | **Mocked / not integrated** |
| Onboarding completion | Aggregate/view contain a completion flag, but no command/event/route updates it | Flow's next/skip routing points to an unregistered route; current location step has no parent next listener | Completion remains false/default or local-only; no durable transition | **Missing / dead end** |
| Client home/feed | No connected feed API or home experience | `ClientFeed.vue` displays placeholder text and an avatar button | No feed data | **Placeholder** |
| Native media/location | Tauri camera, gallery, geolocation, and custom settings-plugin code exists | Active avatar and discovery screens call native APIs | Files upload to Cloudinary after a successful path; permissions are device-owned | **Code present; platform behavior unverified** |
| Localization | EN/FR dictionaries and Vue I18n are configured | Auth uses some translation keys; onboarding/discovery copy is largely hardcoded | Locale preference is localStorage only | **Partial; key namespace mismatches exist** |

## 4. What is actually persisted

### Persisted today, when its corresponding path is called

| Data | Location | Notes |
|---|---|---|
| Email, password hash, full name, account-active flags | PostgreSQL `user_credentials` | Relational auth/account record |
| Date of birth, gender, email-verified state, profile-enabled flags | Account CQRS events and `user_views` JSONB projection | Not all of these fields live in `user_credentials` |
| Verification token hash, expiry, verified timestamp | PostgreSQL `email_verifications` | Raw code is sent to email/console; hash is stored |
| Refresh-session metadata | Redis | Seven-day TTL; current code uses Redis, not the SQL refresh-token table |
| Avatar image bytes | Cloudinary | Direct signed upload from client |
| Avatar URL and crop metadata | Client-profile event stream and `user_views` projection | Projection field is currently spelled `crop_cordinate` |
| Semantic haircut style tags | Client-profile event stream and `user_views` projection | Only when the style-preferences endpoint is called; active UI does not call it |
| Barber-follow event | Client-profile aggregate/view design | Handler/application method exists, but no HTTP route or working barber profile path exposes it |

### Not durably persisted by the active client

- Selected haircut photo cards/category state are transient UI state; they are not intended to be durable profile preferences.
- City, GPS coordinates, and search radius.
- Followed demo barber IDs.
- Discovery filters and current onboarding step.
- Onboarding completion.
- Avatar removal and re-crop changes made to an already-saved image.
- The final client-feed/home state.

Pinia state is in-memory here; it does not survive a process restart. The presence of a PostgreSQL column, JSONB field, migration, or aggregate property does not prove that a write path exists.

### Database/schema items that are not currently connected to an active workflow

- The SQL `refresh_tokens` table is not the store used by `session_management.rs`.
- `user_shop_memberships` and `resolve_tenant_role` are not connected to a tenant-aware auth/authorization workflow.
- The haircut catalog exists only as hardcoded Rust/TypeScript mock data; there is no catalog schema or repository.
- Barber location/PostGIS tables and indexes are not connected to a location write/search API.
- Several indexes anticipate city, radius, and barber discovery data that the current application does not populate.
- server/docker-compose.yml already defines a local mediagis/nominatim:5.3 service bound to 127.0.0.1:8081, with a persistent nominatim_data volume and /status health check. The runtime env file is server/src/infrastructure/nominatim/.env; the committed .env.example describes an Algeria Geofabrik address import. No Barberaus provider adapter, API endpoint, or application call was found.
- Shop, appointment, booking, membership saga, barber schedule, queue matrix, and shop-view source files are mostly empty placeholders. They are not implemented product capabilities.

## 5. Server-side findings

### 5.1 Authentication and account consistency

1. **Signup has a multi-store consistency gap.** The credentials row is written, then a user registration event is written, then verification state/email is prepared. CQRS failure triggers a compensating credential deletion. A later verification-record or email-provider failure can still leave a registered user/event behind even though the client sees a failed signup response.
2. **Email send failure can strand verification.** The verification row is created before sending. If sending fails, the row remains valid. A subsequent prepare/resend call sees a valid unexpired row and returns without sending another code.
3. **Resend is not a usable UX yet.** The server route and client wrapper exist, but the verification screen has no resend control. The service's current behavior also means a still-valid code is not resent.
4. **Verification updates two systems in separate steps.** The SQL transaction marks the verification used and activates the account; afterward, the CQRS `VerifyEmail` event is emitted. If that event write fails, the relational account is active while the event/view and profile-initialization saga remain behind. The verification code is already consumed, so ordinary retry cannot repair the mismatch.
5. **The profile-initialization saga swallows failure.** It logs an initialization error and returns; no durable retry/reconciliation mechanism was found. A verified client can therefore be left without a client profile.
6. **Unverified-user cleanup only removes relational records.** The login path can delete a user whose pending verification record disappeared, but the deletion path does not remove that user's CQRS event/view data.
7. **Validation is inconsistent.** The client validates email format and an eight-character minimum password; the server validates name presence and age but does not enforce equivalent email/password rules or canonicalize email. Login has no equivalent request validation.
8. **Verification protection is incomplete.** No rate limiting, attempt counter/lockout, or abuse-control middleware was found for signup, verification, login, or resend. The code comments reference a 72-hour worker, but no such worker was found in the repository.

### 5.2 Session and HTTP security

1. Refresh rotation is Redis `GET` followed by `DEL`, not one atomic operation. The source itself documents the concurrent-refresh race.
2. A failure after deleting the old token but before creating the replacement can terminate a valid session.
3. Logout accepts the authenticated access token and a separately supplied refresh token; the handler does not compare the refresh token's Redis user ID with the authenticated user's ID before deleting it.
4. Refresh cookie creation and clearing use different SameSite values; the cookie is not marked Secure. Production cookie behavior needs an explicit HTTPS policy.
5. CORS is hardcoded to local development origins. Production origins are not configured.
6. The API's `/health` route is liveness only; it does not establish database or Redis readiness.
7. The auth middleware verifies the bearer token and Redis blacklist, but protected client-profile routes do not enforce that the token's active profile is CLIENT.

### 5.3 Client profile and projection model

1. The client-profile aggregate has fields for city, search radius, selected styles, followed barbers, and onboarding completion, but the current command/event set does not provide full write operations for those fields.
2. There is no completion event/command, location update event/command, unfollow operation, avatar-delete operation, or preference-replacement operation.
3. Style updates are append-only. An empty selection is accepted by DTO/service validation, but it produces no meaningful clear/replace operation.
4. The projection appends style values without deduplication. The test in `unified_user_view.rs` expects duplicate suppression, while the implementation shown in that file appends every event value. The root README also reports this projection test as failing. This must be reproduced locally; no test result is claimed by this audit.
5. The same `user_views` table is used by separate account and client-profile CQRS query repositories. An interleaved event-stream integration test should confirm that updates from both aggregates merge into the same JSON view without version/overwrite loss.
6. The avatar projection field is named `crop_cordinate`; correct it only with a backwards-compatible projection/migration strategy after checking any persisted rows and DTO mapping.
7. Barber-profile view types and follow validation exist, but no BarberProfile aggregate/init workflow populates those views. The follow path is therefore not operational.

### 5.4 Backend/API surface

The routes actually mounted by `main.rs` are:

- `GET /health`
- `POST /api/v1/auth/signup`
- `POST /api/v1/auth/login`
- `POST /api/v1/auth/verify-email`
- `POST /api/v1/auth/resend-verification`
- `POST /api/v1/auth/session/refresh`
- `POST /api/v1/auth/session/logout`
- `GET /api/v1/client/avatar/signature`
- `POST /api/v1/client/avatar`
- `PUT /api/v1/me/style-preferences`
- `GET /api/v1/style-photos`

Not found as mounted routes: client profile GET on `main`, location write/read, barber search, barber profile, follow/unfollow, onboarding completion, feed, booking, shop management, or WebSocket endpoints.

## 6. Client-side findings

### 6.1 Routing and lifecycle

1. Signup and successful verification route into onboarding. Login always routes to `/clientfeed`.
2. The router's global guard checks authentication only; it does not load the profile or decide whether onboarding is incomplete.
3. The authenticated root route redirects to the placeholder client feed.
4. The active onboarding route map sends the style step to location and location to `onboarding-barbers`, which is not registered.
5. `OnboardingFlowView.vue` only wires next/skip listeners for avatar and style. The active location/discovery view emits next, but the parent provides no listener for that route.
6. The flow only emits a completion event for the missing barber route. No parent consumes the event, and no server command records completion.
7. The result is a dead-end onboarding journey and no reliable resume/complete behavior after login or app restart.

### 6.2 Avatar flow

The first-time avatar path is the most complete client feature: select/capture, crop, request signature, upload to Cloudinary, and save URL/crop metadata to the API.

Gaps:
- Main does not restore saved profile data after app restart.
- Re-cropping an existing saved avatar updates local preview/crop values but does not upload or send the changed metadata to the server because there is no new raw file.
- Removing an existing avatar clears local state only; no server delete API exists.
- `retrySave` exists in the upload composable but is not exposed to the active view. A save failure can lead to a repeated upload instead of retrying the already-uploaded asset.
- Crop metadata is sent, but the API stores it in the projection with the current misspelled key.
- Gallery/camera/native behavior has not been verified on physical Android or iOS devices.

### 6.3 Haircut preferences

1. The active screen uses its own local catalog and does not call the backend catalog route.
2. The backend's `all` category IDs and the client's `all` category IDs differ for five of six entries. Those client IDs would be rejected by the backend resolver if submitted.
3. Client selection is held in an in-memory array. No client save call is made.
4. The backend accepts photo IDs, resolves them to normalized semantic tags, and discards the original IDs.
5. The backend operation is append-style, not replacement-style; the user cannot reliably remove previous tags or clear preferences.
6. The UI requires at least three cards, while the backend accepts an empty array and does not enforce the same minimum.
7. Because semantic tags are many-to-many, they cannot be reverse-mapped to exact selected photo cards. This is intentional: the cards are illustrative prompts, while the semantic tags are the durable preference.

### 6.4 Location and discovery

- The active discovery screen uses four static barber records. Distances, ratings, services, availability, and filtering are illustrative.
- GPS permission/position retrieval is implemented in the Tauri client, but the result is stored only in Pinia. It does not reverse-geocode or persist.
- Manual city entry is local-only and intentionally clears old coordinates; it does not geocode.
- The UI's location step is effectively part of a discovery mockup, not a persisted profile setup path.
- Filter radius defaults are inconsistent: client store defaults to 5 km, backend view initializes to 10 km, and filter reset uses 10 km.
- The onboarding store tracks selected follow IDs locally; no active follow API is called.

### 6.5 Placeholder and duplicate client code

The following files/components need an explicit keep/remove/defer decision after confirming references:

- `client/src/components/Onboarding.vue`: a large legacy prototype, not used by the active router. It contains separate fake barber/style data and calls a hardcoded `/api/v1/client/onboarding` endpoint that is not mounted.
- `client/src/components/onboarding/avatar/AvatarCameraPreview.vue`: older preview-only camera component; the active route uses `views/client/onboarding/OnboardingAvatarCameraView.vue`.
- `client/src/components/onboarding/avatar/_OnboardingAvatarCameraView.vue`: duplicate camera implementation; not the active routed camera view.
- `client/src/composables/useAvatarCamera.ts`: older HTML file-input camera helper; active avatar route uses the native camera plugin path.
- `client/src/components/onboarding/avatar/PermissionNotices.vue`: opens a browser `about:preferences` URL; it is not appropriate as a native mobile settings flow.
- `client/src/transport/websocket.ts`: hardcoded local WS URL and reconnect logic; no matching WebSocket server route is mounted.
- `client/src/stores/shop.ts` and `schedule.ts`: zero-byte placeholders (proposed for deletion in PR #3).

Do not delete non-empty candidates until a full import/reference search and owner review confirms they are unused.

### 6.6 Localization and configuration

- English and French resource dictionaries exist, but most onboarding/discovery UI text is hardcoded English.
- Several emitted translation keys do not match the resource namespaces. Examples include `client.network` vs `errors.client.network`, `cloudinary.upload_failed` vs `errors.cloudinary.upload_failed`, and avatar validation keys that omit the `avatar` namespace.
- Client production API fallback is `https://api.yourdomain.com/api/v1`, a placeholder.
- Tauri HTTP capability allowlist only includes the development LAN address and localhost; a production API host must be deliberately allowed.
- Tauri app identifier is still `com.tauri.dev`.
- Android manifest permits cleartext traffic; this must be constrained appropriately for release.
- Camera plugin versions differ between the npm package declaration and Rust plugin dependency; verify compatibility in actual platform builds.
- The iOS location-settings plugin opens the app's Settings page, while the UI copy refers to device-wide Location Services. The user-facing behavior/wording needs alignment.

## 7. Existing tests and evidence gaps

Observed in source:
- Server unit tests exist for selected domain, URL-validation, style-catalog, DTO, and HTTP rejection cases.
- The style projection test's expected result disagrees with the current append implementation; the root README reports one failure.
- The client package has a build script (`npm run build`) but no client test/lint script or visible client test framework.
- Router tests use a lazy PostgreSQL pool for several request-validation/unauthenticated cases; these are not an end-to-end persistence test of signup → verification → saga → profile → avatar/preferences.
- No GitHub Actions workflow was found; this matches the owner's decision to use local verification and conserve Actions minutes.
- Android/iOS builds and camera/gallery/location behavior are not verified by source inspection.

Required local evidence before calling the baseline clean:
1. `cd server && cargo test`
2. `cd client && npm run build`
3. Fix/re-run the known style-projection test and report the full test summary.
4. Exercise signup, verification, login, refresh, logout, avatar upload/read, and profile restore against local PostgreSQL/Redis and a real Cloudinary test account.
5. Build and exercise Android and iOS flows on actual devices/emulators.

## 8. Pull request status and post-audit reconciliation

At the original audit baseline (`ddbe618d06f7d5037f3df4261537a6a803318e9e`), PRs #2 and #3 were open. They have since been reviewed and merged:

- **PR #3 — Normalize repository module structure:** merged as `a5337d5c0099c7f599b9064132f910018e11210b`. Review found a stale `application::segas` import in `server/src/cqrs.rs`; the branch was corrected to import `application::sagas::email_verification::EmailVerificationSaga` before merge. The rename and removal of the two zero-byte client stores are now in main. Runtime compilation remains unverified.
- **PR #2 — Restore persisted client profile:** merged as `eb8099e7692f328d002b37ae44fcf59c85b42a67`. It adds authenticated `GET /api/v1/me/profile`, typed client transport/store integration and hydration after startup session restoration, login and email verification. The durable haircut preference remains semantic tags only; exact illustrative photo IDs are not stored or reverse-mapped. Runtime compilation and authenticated database-backed integration remain unverified.
- **PR #4 — Audit and onboarding roadmap:** documentation-only; merged as `cf095c315230fbbb468b4ecb9aeeab40a47acbda` after resolving it on top of the merged #2/#3 baseline.

Merging #2 and #3 does not mean their test/build acceptance criteria have passed. Those checks are part of A0.

## 9. Gap-closure plan — no new product capabilities

The audit found implementation gaps; the product owner has since confirmed that the completion objective includes real barber suggestions inside the client onboarding journey. The current roadmap at ../delivery/roadmap.md is the source of truth for the A0–A6 sequence. This does not authorize barber self-onboarding, booking, or the future barber/shop management system.

### G0 — Establish a truthful baseline

- PR #2 and PR #3 are now merged; verify the resulting main tree and inspect all remaining module references.
- Reproduce the known projection test failure and capture complete server/client command results.
- Confirm that account and client-profile event streams safely merge into the shared `user_views` row with interleaved events.
- Exercise the profile read route against a real local database and verify the client hydration paths.
- Verify local Nominatim health and the imported Algeria data coverage.
- Update project status with exact current commit and test/build/device evidence.

**Exit:** the merged main baseline has recorded test/build results, profile restore is exercised end to end, the shared projection behavior is verified, and the local Nominatim deployment is characterized. No clean-baseline claim without this evidence.

### G1 — Close the authentication and verification lifecycle

- Make signup failure/retry behavior recoverable when the relational write, event write, verification write, or email send fails.
- Define an idempotent reconciliation strategy for relational account activation and the CQRS `EmailVerified` event.
- Make client-profile initialization retryable/recoverable when the verification saga fails.
- Make resend actually resend or replace a code according to a deliberate policy; surface it in the verification UI.
- Add verification attempt limits/rate protection and align client/server request validation.
- Reconcile the unverified-user cleanup behavior with the CQRS event/view data.
- Make refresh rotation atomic; bind logout's refresh credential to the authenticated user.
- Define production cookie, HTTPS, CORS, and readiness behavior.

**Exit:** signup → verification → profile initialization → login → refresh → logout has defined retry/error behavior and persistence-consistency tests.

### G2 — Complete profile read/write behavior

- Review and locally verify PR #2's profile GET contract, authorization, missing-profile behavior, session bootstrap, login, and account switching.
- Add an authenticated persistence-backed integration test, not only unauthenticated route tests or pure mapping tests.
- Decide how a missing client profile is initialized/recovered after a successful login.
- Confirm how the two CQRS streams update the unified profile view.
- Preserve existing data when correcting the crop field name; don't silently rename persisted JSON.

**Exit:** app restart/login restores the real persisted profile for the authenticated user; missing/incomplete state has a recoverable path.

### G3 — Finish avatar lifecycle

- Decide and implement server semantics for replacing/re-cropping and removing a saved avatar.
- Ensure the active UI only reports success after URL and crop metadata are persisted.
- Expose retry-save so a failed metadata write can reuse the already-uploaded Cloudinary asset.
- Align validation/error keys with the locale dictionaries.
- Verify upload size/type, crop metadata, ownership, failure retry, account switching, and remote restore.

**Exit:** a client can add, view after restart, replace/re-crop, and remove an avatar without local-only false success.

### G4 — Database-backed illustrative haircut catalog and semantic preferences

The current Rust and Vue catalogs are hardcoded mockups. The product owner accepted the normalized PostgreSQL catalog design: photos, collections, photo-collection membership, semantic tags, and photo-tag membership.

**Preference contract confirmed:**
- A photo is an illustrative selection prompt; semantic tags represent the actual preference.
- Keep the existing ClientProfile CQRS event unchanged: StylePreferencesUpdated with selected_styles and updated_at.
- Keep the existing AppendStylePreferences command and append/deduplicate behavior. The API receives temporary selected photo keys, resolves them through the catalog repository, and persists only semantic tags.
- Do not add selected photo IDs to events, aggregate state or user_views. Do not add a new replacement event or a parallel relational preference table.
- Profile restore returns semantic tags. It must not guess which illustrative photo cards were selected.
- Editing/removing already-persisted tags would require a separately agreed domain change; do not alter the event semantics here.

Implement the accepted catalog tables and seeds, replace the Rust constants with a PostgreSQL repository, return tags with catalog entries, and connect the active client to catalog read/save and semantic preference restore.

**Exit:** the active client loads examples from the database and successfully persists/restores the semantic tags represented by the selected examples, while the existing event contract remains unchanged.

### G5 — Complete location resolution with the existing local Nominatim service

The repository already includes a Nominatim service in server/docker-compose.yml: mediagis/nominatim:5.3, container port 8080 exposed to the host at 127.0.0.1:8081, persistent nominatim_data volume, and a /status health check. The committed environment example describes an Algeria Geofabrik PBF address import. This is not merely a future self-hosting example; it is an existing local Compose service definition. The application integration is still missing.

- Verify the local service health and imported-data coverage in the development environment.
- Add a configurable backend provider adapter. Use http://127.0.0.1:8081 when the API runs on the host, or http://nominatim:8080 when it runs in the same Compose network; never hardcode a deployment topology.
- Keep device GPS acquisition on the client and call Nominatim from the backend, not directly from the mobile app.
- Use reverse geocoding with a structured response such as geocodejson; map it to a small Barberaus location DTO.
- Let the user confirm/correct the resolved locality before persisting the agreed client search location and radius through the profile domain.
- Keep manual city entry as a deliberate fallback; do not treat free text as coordinates or add autocomplete by implication.
- Add validation, timeouts, bounded retries, caching, privacy-safe logging and OpenStreetMap attribution.

**Exit:** on target devices, a user-triggered GPS lookup resolves through the local Nominatim service, the user confirms/corrects the result, and the selected search location/radius persist and restore.

### G6 — Replace demo barber discovery with real manually provisioned profiles

The existing onboarding screen is a discovery prototype backed by four hardcoded demo records. The owner wants genuine barber profiles to be suggested during client onboarding. For the initial release, records are populated manually; barber self-onboarding and management are future work.

- Inspect the current user/profile model and reuse the existing PostGIS locations and barber_location_assignments structures where appropriate.
- Define the minimum canonical public barber profile fields required by the actual cards/profile view; avoid a separate throwaway table that future barber onboarding cannot populate.
- Add controlled seed/data operations for initial real barber identities, public profile details and locations. No self-service barber registration or management UI is part of this milestone.
- Add an API query that returns real profiles using the confirmed client location and radius. Use stored geographic coordinates for distance; semantic haircut tags may inform matching only when corresponding real barber specialty/tag data exists.
- Replace all demo data. Never fabricate ratings, reviews, prices, services, opening hours, availability or distances; omit fields for which real data is unavailable.
- If follow remains in the onboarding UI, connect it to real barber identities and the existing follow command/event. Do not claim local-only follow persistence. The current domain has no unfollow event, so do not silently promise durable unfollow behavior.
- Provide a useful no-results state and allow users to adjust their area/radius.

**Exit:** the onboarding screen displays only real manually provisioned barber profiles satisfying the location query; no demo data or invented attributes remain.

### G7 — Close the complete onboarding lifecycle

- Connect every Next/Skip action to a registered route and remove dead-end destinations.
- Persist confirmed client search location/radius and onboarding completion through the profile domain.
- Restore profile data and resume incomplete onboarding after restart/account switch.
- Ensure completed users land on the minimal V1 client destination; do not expand this into a full social feed.
- Define and test required versus optional steps, empty barber results, retries and correction paths.

**Exit:** a new and returning client can enter, pause, resume, complete and reopen the app without dead ends or losing durable onboarding state. The final journey includes semantic style preferences, confirmed location and real barber suggestions.

For the authoritative phase sequence and future-work boundaries, see [the onboarding completion roadmap](../delivery/roadmap.md).

## 11. Working rule until closure

Do not add new product features. Work only on the gaps above, one focused vertical slice at a time. Every slice must identify:
- the user-visible behavior being completed;
- server/domain/API/client/native layers affected;
- persisted data and migration implications;
- tests added and exact local command results;
- remaining unverified platform/provider behavior.

No CI workflow is to be introduced unless the product owner changes the current local-verification decision. No PR is to be merged without explicit product-owner approval.
