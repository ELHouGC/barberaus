# Delivery Handoff — BarberOS Onboarding

**Current branch:** `feat/location-search-suggestions`  
**Base:** `main` at `2464db6db0e53c3f9ef8ec5c1d0afc404c10417d` (PR #14 splash icon correction merged; branch synced with main).  
**Current PR:** [PR #15 — Nominatim location search and refreshed location UX](https://github.com/ELHouGC/barberaus/pull/15), open and unmerged.  
**Current task:** Finish A4.1 manual place search for users who decline geolocation, integrated into the approved inline location-component design. Preserve the existing GPS reverse-lookup and device-settings recovery behavior.  
**Current implementation shape:** Authenticated `POST /api/v1/me/location/search` uses the configured self-hosted Nominatim instance. The inline component provides 400 ms debounced autocomplete with stale-response protection, a compact overlay suggestion list, explicit place selection/confirmation, and a coordinate-free manual-text fallback. Its GPS action immediately invokes a custom native permission bridge without an extra in-card prompt. Android requests runtime location permission before checking device-wide Location Services. iOS requests When-In-Use authorization when the global Location Services switch permits it; if the global switch is off, iOS reports `services-disabled` (it cannot present the app-specific authorization sheet in that state). The existing Settings dialog then appears. Otherwise, the app checks services, retrieves coordinates, calls the authenticated Nominatim reverse endpoint, and requires explicit confirmation. The disabled-device-services path retains the existing settings dialog/open-settings/retry flow. Network country remains an optional trusted Cloudflare `CF-IPCountry` hint, disabled by default, with unrestricted Nominatim fallback.  
**Scope exclusions:** No location/radius persistence (A4.2), no real barber suggestions, no barber self-onboarding, no shop features, and no changes to the discovery filters or barber cards.  
**Verification status:** The product owner reports that the previous Nominatim search implementation passed local checks and Android E2E. The inline UI replacement was committed afterwards and still needs a fresh `npm run build` and Android verification for autocomplete, manual fallback, GPS permission, and Location Services recovery. Server search/reverse logic was not changed by the UI refactor. These new UI checks have not been run in this environment.  
**Production coverage note:** Current local Nominatim import is Algeria-only. Country detection does not add worldwide map data; a global dataset/deployment/update strategy is a separate production infrastructure decision.  
**Review rule:** PR #15 remains open; do not merge without explicit product-owner approval.  
**Next task after A4.1 verification:** A4.2 — persist the confirmed client search location and radius in the client profile and restore them across sessions. Do not start A4.2 before the new UI is reviewed and verified.

## Completed resend slice

- Dedicated `resend_for_verification` service operation rotates an existing pending code or creates one when absent, then sends the fresh code to the email stored for the account.
- Compare-and-swap rotation prevents concurrent requests based on the same previous hash from both sending different codes.
- Conditional creation and the partial unique index enforce at most one pending code per user.
- Verification, resend/create and unverified-account cleanup use the account row as the consistent serialization point.
- The verification screen exposes **Resend verification email** after signup and after login redirects an unverified account to `/verify`.
- The UI uses the existing typed transport method and Pinia auth store action, provides loading/success/error states, disables conflicting verification actions while sending, and clears old digits after a successful resend.
- English and French messages were added.
- Production email-provider outages now receive the public code `EMAIL_DELIVERY_UNAVAILABLE` (HTTP 503); database/event-store outages remain the generic `SERVICE_UNAVAILABLE`.
- When signup fails specifically because the email provider is unavailable, the client explains that account creation succeeded and offers sign-in with the submitted email prefilled. The existing login flow detects the unverified account and directs the user to `/verify`, where resend is available.

## Verification record

- User-run `cd server && cargo test` on the R1–R5 branch: **54 passed, 0 failed, 0 ignored**.
- User-run `cd client && npm run build` on the R1–R5 branch: location-settings plugin build, `vue-tsc -b`, and Vite production build succeeded (144 modules transformed).
- The user confirmed applying `20261210193000_one_pending_email_verification_per_user.sql` and `20261211160000_verification_recovery_outbox.sql` locally.
- A controlled one-time failure after `EmailVerified` was persisted caused attempt 1 to retry after two seconds. The worker completed on attempt 2; the outbox row is `completed`; both `EmailVerified` and `ClientProfileInitialized` exist exactly once; both required `user_views` properties read `true`.
- Worker restart, expired-lease reclamation, concurrent claims, projection-fault replay, and client pending-screen E2E are deliberately deferred to the final E2E verification pass.
- Repository formatting remains deferred to the planned formatting pass.
- PR #7, PR #8 and PR #9 are merged.

## Signup and verification failure matrix — historical pre-R1 audit

This table records the original source audit before R1–R5 was implemented. Its verification-activation and profile-saga conclusions are superseded by the transactional outbox implementation documented below; retain it only as historical design context.

| Boundary | State already committed / side effect | Failure or retry behavior | Existing recovery and residual risk |
|---|---|---|---|
| Password hashing and request validation | No account or event state has been written. | A retry starts cleanly. | No cross-store recovery needed. |
| Insert into `user_credentials` | A successful insert is its own database statement; it is not in the later CQRS operation's transaction. | A normal rejected insert returns an error. A connection failure around commit can leave the caller uncertain whether the insert took effect; signup has no idempotency key. | A later retry may receive `EMAIL_EXISTS`. Login can establish whether the credentials are usable, but signup itself does not resume an earlier attempt. |
| `RegisterUser` CQRS command | The credentials row already exists. The command writes the `UserRegistered` event before query processors run. | If CQRS execution returns an error, `AuthApp::signup` attempts to delete the credentials row, then returns the original CQRS error. | If that compensating delete fails, it is only logged at critical level and the credentials row remains. The credentials delete does not delete rows from `events` or `user_views`; those tables have no FK to `user_credentials`. CQRS query dispatch is after event persistence and has an infallible dispatch interface; the default `GenericQuery` has no configured error handler in this composition, so a projection failure is not a reliable signup rollback signal. |
| Create pending verification row | Credentials and `UserRegistered` event are already present. Pending-code creation is a separate transaction. | If lookup/insert/commit fails before a pending row exists, signup returns an error while the unverified account and registration event remain. | On a later login, `handle_unverified_login_attempt` treats a missing pending row as an orphan and deletes the inactive credentials/verification rows. It does not remove the event stream or user view. A second registration with the same email can therefore encounter a stale `user_views` email uniqueness conflict during projection. No tracked scheduled cleanup worker was found in the repository tree; the 72-hour cleanup is referenced by a comment but is not implemented in the inspected source. |
| Send initial verification email | Credentials, registration event and pending-code hash/expiry are committed before the provider call. The raw code is not stored in the verification table. | Provider failure is returned from signup after those writes. Retrying signup returns `EMAIL_EXISTS`; the signup screen does not retry registration. | The production adapter maps connectivity/timeouts and provider HTTP 408/429/5xx to `AppError::Unavailable` with the public code `EMAIL_DELIVERY_UNAVAILABLE` (HTTP 503); other unavailable dependencies keep the generic code. The signup screen now explains that the account was created and offers sign-in with the submitted email prefilled. Existing login logic identifies the unverified account and routes to `/verify`, where resend is available. Development uses the console sender and does not exercise provider failure. |
| Verify code and activate credentials | `verify_and_activate_user` atomically marks the code used and sets `user_credentials.is_account_active=true` in one PostgreSQL transaction. | After this commits, a later failure cannot make the same code reusable. `AuthApp::verify_email` next reads the account and appends `EmailVerified` to the user event stream. | If that CQRS append fails, the HTTP verification request fails even though the account is active and the code is consumed. Login can still succeed from the credentials table, but the user event stream and identity projection can remain unverified and the profile-initialization saga will not have received the event. There is no repair/reconciliation path in the inspected signup/auth flow. |
| Initialize client profile from `EmailVerified` | The `EmailVerified` event has already been committed. CQRS dispatch then invokes the email-verification saga. | The saga attempts `InitializeProfile` on the separate client-profile aggregate. | The saga only logs an error and returns; it does not persist retry state. The verification request can still proceed to session creation with a missing client-profile aggregate. No retry worker or reconciliation process was found in the tracked source tree. |
| Open session after verification | Account activation, `EmailVerified`, and the profile saga attempt have already happened. | Redis session creation can fail after verification is complete. | The code is already consumed, but the active user can sign in again; this is recoverable through login and does not require resending verification. |

### Design conclusions

1. The resend UI provides the recovery action, and the new signup-specific provider error path now directs the user into it without repeating registration.
2. Signup is not idempotent across its writes. It creates a new user ID per request, commits credentials separately from the event stream, and only compensates the credentials row when the CQRS call reports an error.
3. The most serious downstream split is verification activation in PostgreSQL followed by a separate `EmailVerified` event append, followed by a best-effort profile-initialization saga. The code may be consumed and the account active while the event stream/profile remain incomplete.
4. The missing-pending-code login cleanup assumes missing verification state means an expired/orphaned registration. It cannot distinguish that case from a signup interrupted by a transient database failure. Its delete operation also leaves event-store and projection data behind.
5. A durable recovery design needs explicit registration/verification progress and retryable side effects. A transactional outbox is one candidate, but its transaction boundary must be designed around the existing CQRS event store rather than assumed to be atomic merely because both use PostgreSQL.

## Provider error classification follow-up

The previous blanket mapping of every Resend SDK error to `AppError::Internal` contradicted the `EmailSender` port contract. The production adapter now distinguishes temporary connectivity/timeouts, HTTP 408/429 and provider 5xx from permanent 4xx and unexpected responses. Focused status-classification tests were added; user-run server tests are still needed to verify this latest change. This does not add a delivery queue or retry worker.

## R1–R5 — Transactional verification recovery

**Implementation branch:** `feat/verification-recovery-outbox`  
**Base:** `fix/a1-resend-verification` (merged to main through PR #7)  
**Status:** Server tests, frontend production build, outbox migration, and the injected failure/retry scenario are verified locally by the user. Remaining worker lifecycle and full client E2E scenarios are deferred to the final E2E pass.

### R1 — Atomic activation and outbox insert

- Added `verification_recovery_outbox` with job type, versioned payload, state, attempt count, due time, lease token/expiry, last error, and completion timestamps.
- Unique `(message_type, user_id)` prevents duplicate jobs for the same verification lifecycle.
- The existing activation transaction now consumes the code, activates the account, and inserts the outbox job before committing. Any insert/commit failure rolls all three changes back.
- The migration backfills existing active accounts so legacy accounts stranded by the previous best-effort workflow can be repaired.

### R2 — Idempotent domain recovery commands

- Added `UserAccountCommand::EnsureEmailVerified`.
- Added `ClientProfileCommand::EnsureProfileInitialized`.
- Each command appends the existing business event only when its aggregate is missing the desired state. Repeated execution succeeds without duplicate events.
- Existing strict `VerifyEmail` and `InitializeProfile` commands retain their previous semantics.

### R3 — Durable worker and retry policy

- Added a PostgreSQL outbox port and adapter.
- Jobs are claimed atomically with `FOR UPDATE SKIP LOCKED`; every claim receives a unique lease token.
- A worker can reclaim expired processing leases after a crash or restart.
- Retry backoff starts at 2 seconds, doubles, and caps at 15 minutes. There is no retry-count cutoff in this version; the attempt count and last error remain persisted.
- The verification request makes one best-effort fast-path attempt. Failure to complete downstream work does not undo the already committed activation/outbox transaction or prevent session creation.

### R4 — Event, profile, and projection reconciliation

- The worker executes the two idempotent CQRS ensure commands in order.
- It verifies `identity.is_email_verified` and `client_profile.is_initialized` in the existing shared `user_views` projection.
- If either section is missing, it replays that aggregate's persisted events into its existing `GenericQuery`. Replay and query persistence errors are captured; the job is not marked completed until both required sections can be read back.
- Both production GenericQuery instances now have explicit error handlers. The previous in-process best-effort `EmailVerificationSaga` was removed so there is one recovery orchestrator.

### R5 — Client pending-profile state

- Added a protected `/profile-recovery` route and pending setup view.
- Verification and login route users there when the authenticated profile is not initialized.
- Startup also routes an authenticated session with a missing profile projection to this screen.
- The screen polls profile state every five seconds, offers a manual retry, and returns to onboarding/feed only when the persisted profile becomes ready.
- The English and French copy clarifies that the recovery request is saved on the server and can continue after the app is closed.

### Remaining E2E verification — deferred by product owner

The following checks are intentionally postponed until the final E2E pass:
1. Worker restart with a pending job.
2. Reclaiming a genuinely expired processing lease.
3. Two live worker instances claiming concurrently.
4. Projection-persistence failure followed by QueryReplay repair.
5. Client /profile-recovery automatically transitioning when the projection becomes ready.
6. Complete verification → profile recovery → onboarding flow on Android and browser as applicable.

The previously executed injected failure after EmailVerified is the one verified real-PostgreSQL recovery case. Do not present the deferred cases as passed.

### Operational inspection

Use these queries when checking the local or deployed outbox:

```sql
SELECT
    status,
    COUNT(*) AS jobs,
    MAX(attempt_count) AS highest_attempt_count,
    MIN(created_at) AS oldest_job
FROM verification_recovery_outbox
GROUP BY status
ORDER BY status;

SELECT
    id,
    user_id,
    status,
    attempt_count,
    available_at,
    locked_until,
    last_error
FROM verification_recovery_outbox
WHERE status <> 'completed'
ORDER BY created_at;
```

A pending job is waiting for its `available_at` time. A processing job with an expired `locked_until` is eligible for reclaim. Repeated errors should be investigated before manually changing the row; the worker retries automatically and preserves the last error/attempt count.

## Explicit exclusions

- Do not add resend cooldown/rate limits until product/security policy is defined.
- Do not add an email outbox/worker or signup compensation as part of the resend UI change.
- Do not change existing CQRS events or aggregate semantics without an explicit design decision.
- No GitHub Actions workflow by default.
- No PR merge without explicit approval.


## A3 — Database-backed haircut catalog and semantic preferences

**Branch:** `feat/a3-db-backed-style-catalog`  
**Base:** `main`  
**Status:** Implementation source is present; no local migration, Cargo, or client build has been run for this branch.

### Product and architecture boundary

- Keep the accepted semantic-preference model: example photos are prompts; semantic tag keys are the durable user preference.
- Keep `StylePreferencesUpdated`, its payload/version, aggregate state, and profile projection unchanged.
- Do not persist selected photo IDs in a client aggregate/event/projection or invent selected photos from restored tags.
- Keep selection local in the onboarding draft. The client submits selected catalog photo IDs when the user completes the Style DNA step; the server resolves them to active semantic tags and invokes the existing append command.
- Preserve the current three-card UI threshold as a frontend product rule only. Do not introduce a new backend minimum selection rule in A3.
- The current simple tabbed gallery remains. No catalog-admin UI is part of this task.

### Implemented in the current branch

- Added ordered PostgreSQL migrations for `haircut_style_photos`, `haircut_style_collections`, `haircut_style_photo_collections`, `haircut_style_tags`, and `haircut_style_photo_tags`, plus seed rows for the current Gents, Ladies and All examples.
- Seeded stable photo IDs, localized English/French alt text and collection names, display order, and photo-to-tag mappings. Shared illustrations reuse one canonical photo ID across collections; the old client-only `all-*` aliases are removed.
- Added a repository port and PostgreSQL adapter to list active collections/photos and resolve active selected photo IDs to semantic tags.
- Replaced the static Rust catalog resolver with an injected application service backed by the shared PostgreSQL repository.
- Added public `GET /api/v1/style-photos/collections` and `GET /api/v1/style-photos?category=...` endpoints. The response includes stable photo IDs, image URLs, localized alt text, and semantic tag keys.
- Wired the protected `PUT /api/v1/me/style-preferences` path through that repository-backed resolver before the existing CQRS command.
- Replaced the active Vue hardcoded card arrays with typed catalog API loading, localized text selection, loading/empty/error/retry states, and save-on-continue behavior. Failed saves keep the user's draft selections for retry.
- Added English/French onboarding copy and kept semantic profile tags separate from transient selected photo IDs.

### Remaining verification and review

Run on this branch after pulling the latest commit:

```powershell
cd server
cargo check
cargo test

# Apply the full migration set to a disposable clean database first.
# Then verify the migrated schema and seeded catalog.

cd ../client
npm run build
```

Verify at minimum:
1. Clean-database migration applies in order and all three collections have the expected ordered entries.
2. An already-created development database can apply the two new migrations without changing existing event streams or profile JSONB views.
3. Each photo maps to its configured tags; shared photo IDs resolve consistently across collections.
4. Unknown/inactive IDs are rejected; duplicate request IDs are reported as validation errors; overlapping tags are deduplicated and deterministically ordered.
5. The public collection/photo endpoints return the localized catalog in database order and preserve the existing API response envelope.
6. The Style DNA screen loads the active server catalog, switches collections without stale responses winning, and displays loading, empty, error and retry states.
7. Continue sends the selected catalog IDs through the existing PUT endpoint; the server persists only semantic tags with the unchanged `StylePreferencesUpdated` event. Failed requests do not advance the onboarding flow; retrying does not duplicate tags.
8. After profile reload/restart, semantic tags are restored, and no arbitrary example card is preselected.

The seeded Unsplash URLs were carried forward from the old mock catalog and are **prototype assets**, not approved production content. Review licensing/asset ownership and replace them with approved BarberOS assets before production.

Do not mark A3 complete until local migration, Cargo/client build, and the applicable integration/E2E evidence are reviewed. PR merge still requires explicit product-owner approval.

---

## A2 — Profile restore and avatar lifecycle

**Implementation branch:** `feat/a2-avatar-lifecycle` (merged through PR #9)  
**Base:** `main`  
**Status:** The avatar domain, saved-asset schema, onboarding ID plumbing, and explicit-delete Cloudinary outbox are merged. The user confirmed `cargo check` and `npm run build` on the final A2 stack. Full `cargo test`, clean-database migration verification, and final E2E remain outstanding.

### Product behavior

- Keep the existing onboarding avatar UI and actions. Do not add a photo gallery, management screen, or extra onboarding steps.
- **Replace** uploads a new photo, gives it a fresh asset ID, selects it, and retains the previously selected photo in the saved library.
- Re-uploading identical image bytes is a new saved-photo instance. Do not deduplicate by content.
- **Remove** is an explicit permanent deletion of the currently selected photo. It clears the profile selection and schedules only that asset for Cloudinary deletion.
- Re-cropping updates metadata for the same asset ID and source URL; it does not upload another copy.
- Upload/save retry keeps the same logical asset ID. A fresh user-initiated upload receives a new ID.

### A2 implementation on this branch

- Keep the original Cloudinary source asset URL separate from the crop-transformed display URL.
- Render the saved crop from persisted coordinates using a Cloudinary `c_crop` delivery transformation.
- Add `asset_id` to the avatar upload/save contract and selected-avatar profile response.
- Maintain `avatar_assets` as the saved-photo library. Each row contains the owner, asset ID, original URL, crop metadata, lifecycle status, selected state, and timestamps. A partial unique index enforces at most one selected available asset per user.
- `AvatarUpdated` inserts or updates the corresponding saved asset and changes selection. A replaced asset becomes unselected but remains `available`; it is not deleted.
- `AvatarRemoved` carries the selected asset ID. Its PostgreSQL event trigger marks that exact row `deletion_pending` and inserts the cleanup outbox row in the same transaction.
- The cleanup outbox references the saved asset, and the worker only destroys an asset in `deletion_pending` state that is not selected. On provider success the asset and outbox completion state are committed together.
- The worker leases jobs with `FOR UPDATE SKIP LOCKED`, retries provider/network errors with exponential backoff capped at 15 minutes, and reclaims expired leases after restarts.
- Sign Cloudinary's server-side `image/destroy` Upload API request from the backend secret and request CDN invalidation. Derive the public ID only from the stored URL after re-validating cloud name, resource type, delivery type, and owner folder.
- A per-user PostgreSQL advisory lock serializes avatar changes and remote deletion. The database trigger validates asset ownership, URL identity, selected status, and deletion eligibility.
- Make upload/save/removal failures retryable. If Cloudinary has returned an asset URL but saving profile metadata fails, retry only the metadata write using the same asset ID and URL.
- Skipping onboarding discards unsaved edits without clearing an already-persisted avatar.

### A2 boundary and migration reset

The schema migration `20261212143000_avatar_asset_cleanup_outbox.sql` now creates the saved-photo library and the asset-specific deletion outbox. It intentionally has no data-preservation backfill because the development database may be reset at this stage. **Reset the local development database and re-run the full migration set from a clean database before starting this branch.** Do not rely on an old copy of this migration that may have been applied previously.

Cloudinary deletion is asynchronous. Backups may retain deleted assets when provider backups are enabled, and CDN invalidation is eventually consistent; the implementation does not promise immediate erasure from every provider backup/cache.

### A2 local checks

Run on the A2 branch after the clean migration reset:

```powershell
cd server
cargo test

cd ../client
npm run build
```

The user confirmed `cargo check` and `npm run build` passed on the final A2 stack. The previously verified 54 server tests and the one injected PostgreSQL recovery scenario belong to the R1–R5 base, not the final A2 stack. A full `cargo test`, clean-database migration reset, and final E2E remain pending.

### Final E2E checklist — intentionally deferred

1. Upload first photo; verify one `avatar_assets` row, selected state, and profile response asset ID.
2. Replace it with a different photo; verify the first row remains `available` and unselected, the new row is selected, and no cleanup job is created.
3. Upload the same image bytes again; verify a distinct asset ID/Cloudinary URL and a separate saved row.
4. Re-crop the selected photo; verify its ID and URL stay unchanged and only crop metadata changes.
5. Remove the selected photo; verify only that row becomes `deletion_pending`, its outbox row is created atomically, and the profile selection clears.
6. Verify the worker destroys the exact asset, marks the asset `deleted`, marks the outbox row `completed`, and handles provider not-found idempotently.
7. Verify provider failure/retry, worker restart, expired-lease reclamation, and concurrent claims.
8. Verify upload-save failure retry uses the same asset ID and URL; verify remove retry does not create another removal event.
9. Verify onboarding Skip preserves a previously saved selection and discards only unsaved edits.

Use disposable Cloudinary test credentials or an isolated test folder for destructive E2E scenarios.

### Avatar cleanup operational inspection

```sql
SELECT
    status,
    COUNT(*) AS jobs,
    MAX(attempt_count) AS highest_attempt_count,
    MIN(created_at) AS oldest_job
FROM avatar_asset_cleanup_outbox
GROUP BY status
ORDER BY status;

SELECT
    job.id,
    job.asset_id,
    job.user_id,
    job.source_event_sequence,
    asset.asset_url,
    asset.status AS asset_status,
    job.status AS job_status,
    job.attempt_count,
    job.available_at,
    job.locked_until,
    job.last_error
FROM avatar_asset_cleanup_outbox AS job
JOIN avatar_assets AS asset ON asset.id = job.asset_id
WHERE job.status IN ('pending', 'processing')
ORDER BY job.created_at;
```

- `pending`: waiting for its due retry time or the next worker poll.
- `processing`: currently owned by a lease; an expired lease can be reclaimed.
- `completed`: Cloudinary confirmed deletion (including an idempotent not-found result), and the asset row is `deleted`.
- `skipped`: the stored asset URL failed owner/cloud validation; the asset is marked `deletion_failed` and requires investigation.

The worker runs inside the API process and resumes from PostgreSQL after restart. It retries provider/network failures indefinitely with a 2-second exponential base capped at 15 minutes; inspect `last_error` before manually changing a job.



## Current task — Native Android launch splash (PR #12)

**Implementation branch:** `feat/mobile-startup-loading-screen`  
**Target platform:** Android (the user's current physical-device workflow).

- Added AndroidX `core-splashscreen` 1.2.0, compatible with the app's minSdk 24 and using the Android platform SplashScreen API on Android 12+.
- Added `Theme.barberaus.Starting` with a dark Barberaus background, custom amber scissors vector icon, and `postSplashScreenTheme` pointing to the existing app theme.
- Applied the starting theme to the launcher Activity and call `installSplashScreen()` before the Activity's `super.onCreate()`.
- Kept the static HTML/CSS loading shell as a **WebView bootstrap fallback**, not as a replacement for the native launch splash. The native launch surface transitions into this shell while the existing async session refresh/profile restoration finishes; Vue replaces the shell when the app mounts.
- No auth/session/router logic or Tauri CSP was changed.

### Required local verification

Run from `client/`:

```powershell
npm run build
npm run tauri android dev
```

Verify on the Samsung Android device:
1. Cold launch: Android's native launch splash appears first, then the Barberaus WebView loading shell, then ClientFeed after session/profile restoration.
2. Expired or signed-out session: native splash → WebView loading shell → Login.
3. Temporary API delay: the loading shell remains visible; no blank/white interval.
4. Warm resume from background: Android should follow its normal warm-resume behavior; do not expect the cold-start splash on every resume.

**Not yet verified:** local Gradle/Kotlin resource linking, Android device appearance, and the transition timing. Do not merge PR #12 until the user confirms the Android build and device flow.

This PR currently implements the Android native launch experience. It does not claim an iOS native launch-screen customization; iOS requires its own native launch storyboard/assets and device verification.
