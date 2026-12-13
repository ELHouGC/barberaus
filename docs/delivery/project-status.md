# Barberaus — Project Status

**Snapshot date:** 2026-12-13  
**Inspected application baseline:** `main` at `aa9cafe660edefcc1f25e699b0d7e03f65a29bf9` (PRs #15 and #16 merged)  
**Current implementation branch:** `feat/postgis-barber-discovery` (not yet opened as a PR)  
**Current release focus:** V1 — Client onboarding and profile management  
**Overall status:** Early-stage V1 Android/iOS client implementation. A1 recovery, A2 saved-avatar lifecycle, and A3 database-backed haircut catalog are merged. A4.1 location resolution and native permission serialization fixes are on `main`. The PostGIS-backed real-barber discovery slice is being implemented on the current feature branch. The new migration, API and client integration have not yet been verified with local Cargo tests, a client production build, database migration, or Android/iOS E2E.

> This status combines source inspection with user-reported local results. The R1–R5 branch previously passed 54 server tests and the client production build; the final A2 stack was subsequently confirmed with `cargo check` and `npm run build`. PR #10's migration syntax issue was corrected and the user later reached the Style DNA step in Android E2E. This does not establish a full Cargo/client test baseline for A3. Broader A1/A2 recovery E2E, A3 integration coverage, iOS behavior, and the current splash-icon follow-up verification remain outstanding.

## Product/platform decisions

- **Confirmed:** V1 is the client application for Android and iOS only.
- **Confirmed:** A future barber/shop management system is intended to support desktop and mobile.
- **Not decided:** The future management system's exact app boundaries, user roles, shared UI strategy, and desktop/native implementation.
- **Not a V1 requirement:** Web or desktop distribution of the client application.
- **Confirmed onboarding scope:** Real barber profile suggestions are part of V1 client onboarding. Initial barber profiles will be populated manually through controlled data operations.
- **Not in this onboarding scope:** Barber self-onboarding, shop management, booking, notifications, or payments.

## Current implementation snapshot

The table distinguishes source code presence, active client integration, and durable storage. A route/component is not considered a completed workflow merely because it exists.

| Capability | Observed state | Persistence/integration notes |
|---|---|---|
| Signup and login | Real connected happy paths | Credentials and account state persist across PostgreSQL and CQRS, but failure recovery is incomplete. |
| Email verification | PR #7 and PR #8 merged | R1–R5 adds atomic activation/outbox insertion, idempotent CQRS ensure commands, a leased `SKIP LOCKED` worker with capped exponential retries, projection verification/replay, a backfill for existing active accounts, and the client pending-profile experience. The R1–R5 branch previously passed `cargo test` (54/54), `npm run build` (144 modules), and the outbox migration. A controlled failure after `EmailVerified` resulted in a retry and completion on attempt 2; both domain events exist exactly once and both required projection flags are true. The user later confirmed `cargo check` and `npm run build` on the final A2 stack. Worker restart, lease-reclaim, concurrent-claim, projection fault replay, and complete client E2E tests remain deferred. Resend cooldown/rate limiting and durable email-provider delivery remain separate work. |
| Session refresh/logout | Real Redis-backed flow | Client calls refresh on startup and after eligible 401s; refresh rotation is not atomic and cookie parity/security need work. |
| Client profile creation | Durable verification recovery implemented; E2E scenarios deferred | Outbox worker idempotently ensures the client-profile event and reconciles the shared read model. One PostgreSQL failure-injection case after `EmailVerified` was recovered on attempt 2 with one event per aggregate. Full restart/concurrency/projection E2E checks are scheduled for the final pass. |
| Profile read/restore | Backend API verified; client hydration wired | Authenticated GET returns initialization state, avatar source URL/crop metadata, and semantic style tags. Session startup/login/verification restore the profile before onboarding. Saved avatar crop now gets a Cloudinary display transformation while preserving the original source URL for future edits. |
| Avatar lifecycle | PR #9 plus recrop fix PR #11 merged | Onboarding keeps its simple replace/remove UI. A new upload gets a distinct asset ID; replacement retains the prior saved photo. Re-crop updates metadata for the same asset. Explicit Remove schedules only the selected asset for Cloudinary deletion. PR #11 avoids exporting a canvas containing a remote Cloudinary image; the user confirmed the Android recrop flow works after the fix. Full lifecycle and cleanup-worker E2E remain pending. Cloudinary backups may retain copies when enabled; CDN invalidation is eventually consistent. |
| Haircut catalog | A3 merged through PR #10 | The normalized PostgreSQL schema/seed, repository adapter, localized read endpoints, and Style DNA client integration are on `main`. The initial migration's SQL corruption was corrected in PR #10; the user subsequently exercised the app through gallery selection and Style DNA. The full migration/Cargo/client verification matrix is not yet recorded as passed. Seed images require licensing/asset review before production. |
| Haircut preference save | A3 merged; broad regression verification pending | The protected client step submits selected catalog photo IDs. The backend resolves active IDs through PostgreSQL and invokes the existing append command with sorted unique semantic tags. The existing CQRS event/payload remains unchanged and persists tags only. |
| Haircut preference restore | Semantic-tag hydration wired | Profile hydration restores semantic `selected_styles` into the onboarding store. Exact selected illustration IDs are intentionally not restored or guessed. |
| Location permission/GPS | Reverse lookup, manual place search and native permission fix are merged on main | Tapping Use my current location invokes native authorization; Android asks runtime permission before checking global services, while iOS reports services-disabled when global Location Services prevent the app-specific prompt. GPS coordinates are reverse-resolved and remain pending until explicit confirmation. Manual Nominatim suggestions use the authenticated API, a compact dropdown and explicit selection/confirmation; free text remains coordinate-free. The existing Location Services settings/retry flow is retained. Client position is now deliberately transient: entering discovery clears any prior point and no position/radius is saved to the profile. The merged path still needs a fresh client build and device E2E. |
| Nominatim | Reverse lookup and text search integrated on main | PR #13 added the configured reverse adapter; PR #15 added authenticated text search through the same instance. The inline UI uses a 400 ms debounce and stale-response protection. Trusted Cloudflare IP-country remains optional and disabled by default, with unrestricted fallback. Current dev import is Algeria-only; global production data coverage is separate infrastructure work. Photon is not included in this task. |
| Barber suggestions | PostGIS discovery implementation in progress on `feat/postgis-barber-discovery` | The branch adds canonical public barber profiles with optional account linkage, uses the existing PostGIS `locations` and `barber_location_assignments` tables, and exposes an authenticated radius query. The static demo dataset and mock cards are removed; the client requests results only after a geocoded location is confirmed. No fake barber seed data is included; genuine profile/branch records still need provisioning and local query verification. |
| Follow persistence | Not part of the current discovery slice | The follow button is removed rather than reporting local-only success. A durable follow/unfollow workflow can be designed separately against canonical barber IDs. |
| Onboarding completion | Flow wiring incomplete; one-time, non-resumable behavior is the product rule | Client profile initialization already happens during email verification, before onboarding. Completion, skipping or closing/reopening does not need to initialize the profile again. The separate `onboarding_completed` field defaults to false and currently has no command/event that updates it. The first-run flow is one-time: after skip/exit or closing the app, the next launch goes to home rather than reopening onboarding. Route progression still contains an unregistered destination, and the home screen remains a placeholder. |
| Client landing/home | Placeholder | ClientFeed.vue contains placeholder content, no persisted profile/feed integration. |
| Startup loading experience | Native Android launch splash plus WebView bootstrap fallback merged through PR #12; icon correction merged through PR #14 | AndroidX SplashScreen compat is configured for API 24+; Android 12+ uses the platform SplashScreen API. After the native splash, the static HTML/CSS shell remains visible while `main.ts` restores session/profile before Vue mounts. PR #14 corrected the scissors drawable sizing; physical-device appearance still needs the user's Samsung confirmation. iOS native launch customization is not included. |
| Native Android/iOS | Integration code present | The user has exercised Android gallery selection and saved-avatar recropping. Broader camera, location, settings and iOS behavior remain unverified. |

## Local verification evidence — 2026-12-10

### Server

Command: `cd server && cargo test`

- 41 tests ran.
- 40 passed.
- 1 failed: `domain::views::unified_user_view::tests::style_preference_projection_appends_event_styles_without_duplicates`.
- Actual projection output repeated `curly` and `fade`; the expected output contained each semantic tag once.
- The projection fix on PR #6 now deduplicates tags in first-seen order. It does not change the existing `StylePreferencesUpdated` CQRS event or aggregate append behavior.
- On the PR #6 working branch, the user reran `cargo test`: **41 passed, 0 failed**.

The compiler also reported seven dead-code warnings (including the unused registered-at helper and currently unmounted follow-barber types/handler/application method and unused access/barber error variants) and one unused `validator` dependency warning. These are observations for later reference/cleanup, not additional work included in PR #6.

### A1 resend verification — latest user verification

- Latest user-run `cd server && cargo test`: **51 passed, 0 failed**, including the five resend service tests, three Resend-adapter error-classification tests, and two HTTP problem-classification tests.
- Latest user-run `cd client && npm run build`: the location-settings plugin build, `vue-tsc -b`, and Vite production build succeeded; Vite transformed 142 modules.
- The user confirmed applying migrations `20261210193000_one_pending_email_verification_per_user.sql` and `20261211160000_verification_recovery_outbox.sql`.
- Latest R1–R5 server test result: **54 passed, 0 failed, 0 ignored**.
- Latest frontend production build: succeeded with `vue-tsc -b` and Vite (144 modules transformed).
- Injected failure between aggregate commands: attempt 1 failed after the identity event was persisted; the worker retried and completed on attempt 2. The outbox row is completed, each expected event count is one, and both required `user_views` flags are true.
- Worker restart, expired-lease, concurrent-claim, projection-replay fault injection, and complete client recovery E2E remain deferred to the final E2E pass.
- Formatting is intentionally deferred to a later repository-wide pass.

### Client

Command: `cd client && npm run build`

- The user confirmed a successful production build after the resend-screen UI was added.
- The latest unverified changes add a recovery message/link on the signup screen for the specific `EMAIL_DELIVERY_UNAVAILABLE` response, preserve the original submitted email when navigating to sign-in, and use the existing unverified-login redirect to reach the verification screen.
- Rerun the client build on the current PR #7 head before treating this final recovery UI as verified.

- The initial `npm run build` failed with TS2307 resolving `tauri-plugin-location-settings-api` from `OnboardingDiscoverView.vue`.
- The user reports that running `npm install` repaired local package linking.
- After the plugin tsconfig was restored to its original `noEmit: true` setting, the user reran `npm run build` on the latest PR #6 head. The plugin Rollup build succeeded; Vite 8.3.5 transformed 142 modules and completed the production build.

### Authenticated profile read

- The user authenticated against the local API and called `GET /api/v1/me/profile`.
- Response: `success=true`, `is_initialized=true`.
- Persisted avatar returned: Cloudinary URL plus crop coordinates `{x: 0, y: 128, width: 765, height: 765}`.
- `selected_styles` returned an empty array for this account. This is a valid empty preference state, not a retrieval failure.
- The backend read path and projection record are verified. Source inspection confirms the email-verification saga initializes the client profile before onboarding, then the client restores profile data after startup session refresh and after login/verification. A later launch goes to home instead of resuming onboarding. The current home is a placeholder and has no separate avatar surface for visual confirmation. The separate `onboarding_completed` field remains false by default and is not changed by the current command/event set.

### Nominatim and Docker

- `docker compose ps` reported the Nominatim, application PostgreSQL and Redis containers healthy after the failed PBF download was replaced with a fresh download.
- `curl.exe -i http://127.0.0.1:8081/status` returned HTTP 200 with body `OK`.
- A reverse request to `/reverse?format=geocodejson&lat=36.7589&lon=3.0101` returned a FeatureCollection containing an Algeria result and `country_code=dz`. This verifies data coverage for the supplied test coordinate, not all of Algeria.
- The current local Docker inventory contains only `server-nominatim-1`, `server-postgres-1` and `server-redis-1`, with named volumes `server_nominatim_data`, `server_postgres_data` and `server_redis_data`.

## Actual persistence inventory

### Persisted through currently existing paths

- Email, password hash, full name and account flags: PostgreSQL user_credentials.
- Account identity, verification and profile-enabled facts: user-account CQRS events and user_views JSONB projection.
- Verification hashes, expiry and use state: PostgreSQL email_verifications.
- Refresh sessions: Redis, with seven-day TTL.
- Uploaded avatar bytes: Cloudinary.
- Saved asset identity, source URL/crop metadata, selection and deletion lifecycle: `avatar_assets`.
- Selected avatar ID/URL/crop metadata: client-profile events and `user_views` projection.
- Semantic haircut tags: client-profile events and user_views only when the prototype preference endpoint is called.

### Not durably persisted by the active client

- Catalog entries or their collection membership/order.
- Selected illustration cards are transient UI state; semantic tags are the durable preference.
- Current location coordinates, resolved locality/city, and search radius.
- Followed demo barbers and discovery filters.
- Current onboarding step and completion state.
- Avatar photo replacement, explicit removal, and re-crop metadata are now implemented in the A2 branch; local schema/build verification and final E2E remain pending.

### Important schema/source distinctions

- SQL refresh_tokens exists but the current session flow uses Redis.
- The PostGIS locations/barber_location_assignments tables are designed for barber/business locations; they are not populated by the client's current location UI.
- The client profile aggregate has some location and completion fields, but the current command/event set does not fully write them.
- Barber location indexes, shop/booking scaffolding and empty projection files are not proof of working product workflows.

## Pre-M0 cleanup

The immediate plan is to close the gaps in existing implementation before starting new feature development. See [Pre-M0 cleanup roadmap](roadmap.md).

1. Establish a truthful local test/build baseline and reconcile the open structural PR.
2. Make signup, verification, session and profile initialization recoverable.
3. Complete profile restoration and the avatar lifecycle.
4. Replace the duplicate haircut mockups with the accepted PostgreSQL catalog and connect semantic-tag save/restore without changing the existing CQRS event.
5. Complete location resolution through the existing local Nominatim service; keep the client's current position transient and require a fresh selection on each discovery entry.
6. Replace demo barber cards with PostGIS radius suggestions backed by real, manually provisioned barber profiles and stored barber branch locations.
7. Close one-time onboarding progression/skip/exit/completion and the minimal client landing path.
8. Verify native Android/iOS integrations and release configuration.
9. Remove or quarantine duplicate/unused scaffolding only after reference checks.

No phase is considered complete based solely on code presence.

## Onboarding completion objective

The current repository defines a self-hosted Nominatim service in `server/docker-compose.yml`. It uses `mediagis/nominatim:5.3`, exposes host port `127.0.0.1:8081`, and persists its PostgreSQL data in the Compose volume `server_nominatim_data`. The local service passed its health endpoint and a representative Algeria reverse lookup. PR #13 integrated authenticated reverse geocoding; PR #15 adds authenticated text search. The development import remains Algeria-only.

The agreed completion roadmap includes reverse-resolving device coordinates through this local service, explicit user confirmation, and a PostGIS query for genuine nearby barber profiles. The client point and radius are request inputs only and are not persisted in Barberaus profile data. Initial barber profiles will be provisioned manually in the canonical profile/location model so later barber onboarding can populate the same structures. No barber self-onboarding or shop-management UI is included now.

See [Complete client onboarding roadmap](roadmap.md) for the A0–A6 sequence and [the implementation audit](../audits/server-client-implementation-audit-2026-12-09.md) for source findings.

## PR reconciliation

Merged changes:

- [PR #3 — Normalize repository module structure](https://github.com/ELHouGC/barberaus/pull/3): merged as a5337d5c0099c7f599b9064132f910018e11210b. Its stale saga import was corrected before merge.
- [PR #2 — Restore persisted client profile](https://github.com/ELHouGC/barberaus/pull/2): merged as eb8099e7692f328d002b37ae44fcf59c85b42a67.
- [PR #4 — Implementation audit and onboarding roadmap](https://github.com/ELHouGC/barberaus/pull/4): documentation-only, merged as cf095c315230fbbb468b4ecb9aeeab40a47acbda.
- [PR #6 — Deduplicate semantic styles in profile projection](https://github.com/ELHouGC/barberaus/pull/6): squash-merged as 122988ea370754db1031c7735a05744b4a7f3d73. A0 is closed. The client build issue was resolved locally by `npm install`; no plugin config change was included.
- [PR #7 — Resend verification](https://github.com/ELHouGC/barberaus/pull/7): merged.
- [PR #8 — Transactional verification recovery](https://github.com/ELHouGC/barberaus/pull/8): merged as db19f1bcbf80bfd4780946d7d0fc4ac248c3f508.
- [PR #9 — Persisted avatar asset lifecycle](https://github.com/ELHouGC/barberaus/pull/9): merged as 20add5eb31bac1098ba93906dd12296455f8a562.
- [PR #10 — PostgreSQL-backed haircut catalog](https://github.com/ELHouGC/barberaus/pull/10): merged as `0b136ded0acb945aebc6ce028f310cf6daeaab58`.
- [PR #11 — Avoid tainted canvas on saved-avatar recrop](https://github.com/ELHouGC/barberaus/pull/11): merged as `eb655cc462021c3f16f91361e6decbaf787cb22b`.
- [PR #12 — Native Android startup splash and WebView loading fallback](https://github.com/ELHouGC/barberaus/pull/12): merged.
- [PR #13 — Confirmed Nominatim reverse geocoding](https://github.com/ELHouGC/barberaus/pull/13): merged.
- [PR #14 — Native Android splash icon sizing](https://github.com/ELHouGC/barberaus/pull/14): merged; the follow-up drawable sizing correction is on main. Physical-device appearance still depends on local Samsung confirmation.
- [PR #15 — Nominatim text search and inline location UX](https://github.com/ELHouGC/barberaus/pull/15): merged as `820ac27de96619dec7a2474b7d5b40956e892d06`.
- [PR #16 — Android location-plugin serialization fix](https://github.com/ELHouGC/barberaus/pull/16): merged; current main head is `aa9cafe660edefcc1f25e699b0d7e03f65a29bf9`.

No CI workflow has been added.

## Verification and working rules

- Historical baseline: server `cargo test` had 41 passed, 0 failed on the PR #6 working branch.
- R1–R5 verification: user-reported `cargo test` had 54 passed, 0 failed, and the client production build succeeded (144 modules transformed).
- Latest A2 verification: the user confirmed `cargo check` and `npm run build` passed on the final A2 stack. A full `cargo test` for that final stack and clean-database migration verification are still pending.
- A3 verification: the user exercised the Android flow through Style DNA after the migration correction, but the complete migration/Cargo/client verification results have not been supplied.
- Backend `GET /api/v1/me/profile` is verified against local PostgreSQL/CQRS; startup/login profile hydration is wired and source-checked. Profile initialization occurs during email verification, before onboarding, so account-switch isolation and an uninitialized-profile response are not outstanding A0 acceptance checks. Do not reopen onboarding after a fresh launch: it is one-time and non-resumable.
- Native Android/iOS build and device tests are separate required evidence.
- Main includes PRs #7 through #16. The active PostGIS barber-discovery implementation is on `feat/postgis-barber-discovery`; it is not merged.
- No GitHub Actions workflows by default; the product owner chose local verification to conserve Actions minutes.
- Do not merge a PR without explicit product-owner approval.
