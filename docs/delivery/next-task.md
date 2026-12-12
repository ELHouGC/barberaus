# Delivery Handoff — Verification Recovery and Profile Lifecycle

**Current branch:** `feat/a2-avatar-lifecycle`  
**Working base:** `feat/verification-recovery-outbox`  
**Current review chain:** [PR #7](https://github.com/ELHouGC/barberaus/pull/7) merged; [PR #8](https://github.com/ELHouGC/barberaus/pull/8) and [PR #9](https://github.com/ELHouGC/barberaus/pull/9) remain open/draft; PR #9 contains A2.  
**Current task:** A2 — finish persisted avatar re-crop, removal, upload/save retry, and skip-state correctness.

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
- PR #7 is merged. PR #8 remains open/draft and unmerged.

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


## A2 — Profile restore and avatar lifecycle

**Implementation branch:** `feat/a2-avatar-lifecycle`  
**Base:** `feat/verification-recovery-outbox`  
**Status:** A2 implementation now includes transactional Cloudinary cleanup scheduling and the backend worker; local Cargo/npm and migration verification are still required.

### Existing baseline

- Authenticated profile GET and startup/login/verification restoration already exist.
- Profile responses include avatar source URL and crop coordinates.
- The frontend previously restored the original source URL without applying saved crop metadata to its display URL.

### A2 changes on this branch

- Preserve separate fields for the original Cloudinary source asset URL and the crop-transformed display URL.
- Render the saved crop from the persisted crop rectangle using a Cloudinary `c_crop` delivery transformation.
- Re-crop an existing asset from its original URL and persist the new crop metadata without re-uploading the image. Identical avatar URL/crop updates are idempotent in the aggregate, so a retry after an uncertain HTTP response does not append a duplicate event.
- Add `AvatarRemoved` to the client-profile event stream, `RemoveAvatar` to the aggregate command, and a projection handler that clears the avatar.
- When `UpdateAvatar` replaces a different source URL, the new `AvatarUpdated` event includes the old URL as an optional backwards-compatible `previous_avatar_url`; the database trigger schedules that detached old asset. Initial upload, same-asset crop change, and same-value retry do not create an unnecessary cleanup job.
- Expose authenticated `DELETE /api/v1/client/avatar`.
- Add migration `20261212143000_avatar_asset_cleanup_outbox.sql`. An `AFTER INSERT` trigger on `events` creates the cleanup job in the same PostgreSQL transaction as `AvatarRemoved` or an `AvatarUpdated` replacement carrying `previous_avatar_url`, so a crash after the event commit cannot lose the deletion request. Initial uploads and crop-only changes do not enqueue cleanup.
- Add an independent backend cleanup worker started at server boot. It leases jobs with `FOR UPDATE SKIP LOCKED`, retries provider failures with exponential backoff capped at 15 minutes, and reclaims expired leases after restart.
- Sign Cloudinary's server-side `image/destroy` Upload API request from the backend secret; include `invalidate=true` to request CDN invalidation. The API secret remains server-side.
- Derive the public ID only from the original owner-scoped URL after re-validating the cloud name, resource type, delivery type and owner folder. Never accept a client-supplied public ID.
- Serialize avatar mutation events and final cleanup through the same PostgreSQL advisory lock. The worker checks the latest event stream and skips deletion when the exact asset has been reattached.
- Once a removal job exists, reattaching that exact Cloudinary URL is rejected with `AVATAR_ASSET_PENDING_DELETION`; the client must upload the source again to obtain a new remote asset ID. A trigger-level guard under the same advisory lock closes the precheck/event-append race.
- Make upload/save/removal failures retryable. If Cloudinary has returned a successful asset URL but saving profile metadata fails, retry only the metadata write and reuse that URL.
- Skipping the avatar step discards unsaved edits without deleting an already-persisted avatar from local profile state.
- Add aggregate/projection and unauthenticated-delete route tests.

### A2 boundary

Avatar removal removes the profile reference and transactionally schedules backend Cloudinary deletion. Remote deletion is asynchronous and retries after provider errors; it requests CDN invalidation. Cloudinary backups may retain deleted assets when backups are enabled, and cached CDN copies can take seconds to minutes to disappear. The system does not claim immediate physical erasure from every provider backup/cache.

### A2 local checks

Run on the A2 branch:

```powershell
cd server
cargo test

cd ../client
npm run build
```

Apply migration `20261212143000_avatar_asset_cleanup_outbox.sql` on the A2 branch before starting the updated backend.

The final E2E pass should cover first upload, profile reload/crop rendering, re-cropping without a second upload, removal and replacement persistence, transactional outbox row creation from `AvatarRemoved` and replacement `AvatarUpdated` events, backend Cloudinary destroy success, provider failure/retry, worker restart/expired-lease reclamation, duplicate delivery/not-found idempotency, reattaching the same asset before cleanup, failed metadata-save retry, failed removal retry, and skip preserving an existing saved avatar. Cloudinary test credentials must point at a disposable test cloud or isolated test folder.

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
    id,
    user_id,
    source_event_sequence,
    asset_url,
    status,
    attempt_count,
    available_at,
    locked_until,
    last_error
FROM avatar_asset_cleanup_outbox
WHERE status IN ('pending', 'processing')
ORDER BY created_at;
```

- `pending`: waiting for its due retry time or the next worker poll.
- `processing`: currently owned by a lease; an expired lease can be reclaimed.
- `completed`: Cloudinary confirmed deletion, including an idempotent not-found result.
- `skipped`: the exact asset URL was active again when the worker checked the latest avatar event, so it was deliberately not deleted.

The worker runs inside the API process and resumes from PostgreSQL after restart. It retries provider/network/configuration failures indefinitely with a 2-second exponential base capped at 15 minutes; inspect `last_error` before manually changing a job.

