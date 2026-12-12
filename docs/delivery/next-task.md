# Next Task — Signup and Verification Recovery

**Current branch:** `feat/verification-recovery-outbox`  
**Current PR:** [PR #8 — Transactional verification recovery](https://github.com/ELHouGC/barberaus/pull/8) (draft, stacked on [PR #7](https://github.com/ELHouGC/barberaus/pull/7))  
**Status:** PR #7 contains resend/signup-provider recovery. R1–R5 transactional verification/profile recovery is implemented on this branch. Neither PR has been merged.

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

- Latest user-run `cd server && cargo test`: **51 passed, 0 failed**. This includes the two HTTP problem-classification tests for email-provider versus generic dependency outages.
- Latest user-run `cd client && npm run build`: location-settings plugin build, `vue-tsc -b`, and Vite production build all succeeded (142 modules transformed).
- The user confirmed applying migration `20261210193000_one_pending_email_verification_per_user.sql` locally.
- End-to-end resend and provider-failure verification is intentionally deferred until later, as requested.
- Repository formatting remains deferred to the planned formatting pass.
- Do not merge PR #7 without explicit approval.

## Signup and verification failure matrix — source inspection

The failure matrix remains an inspection result; the targeted provider-failure UX described above is now implemented.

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
**Base:** `fix/a1-resend-verification` (stacked after PR #7)  
**Status:** R1–R5 implementation is committed on this branch. The user has not yet run the latest server tests, client build, or the new database migration.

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

### Verification still required

The GitHub connector can write and inspect repository files but cannot execute the project's Windows toolchain or PostgreSQL migration in the user's environment. Do not claim a build or database integration test from source inspection alone.

Run on the implementation branch:

```powershell
cd server
cargo test

cd ../client
npm run build
```

Then apply migration `20261211160000_verification_recovery_outbox.sql` locally and exercise:
1. Normal verification through the immediate fast path.
2. A forced failure after the activation/outbox commit; verify login can proceed and the worker completes the job.
3. Restart the server while a job is pending or leased; confirm it is reclaimed and completed.
4. A failure after `EmailVerified` append and after `ClientProfileInitialized` append; confirm retries do not duplicate events.
5. A failed projection update followed by replay; confirm `user_views` contains both required sections.
6. Two worker instances claiming jobs concurrently; confirm one lease owner per job.
7. The client pending screen transitioning automatically to onboarding/feed after the profile view becomes ready.

No E2E result is claimed until these scenarios have been exercised against PostgreSQL and the actual client.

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
