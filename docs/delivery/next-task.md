# Next Task — Signup and Verification Recovery

**Current branch:** `fix/a1-resend-verification`  
**Current PR:** [PR #7 — Explicit email verification resend](https://github.com/ELHouGC/barberaus/pull/7)  
**Status:** Backend resend and the verification-screen resend action are implemented. PR #7 remains open and unmerged.

## Completed resend slice

- Dedicated `resend_for_verification` service operation rotates an existing pending code or creates one when absent, then sends the fresh code to the email stored for the account.
- Compare-and-swap rotation prevents concurrent requests based on the same previous hash from both sending different codes.
- Conditional creation and the partial unique index enforce at most one pending code per user.
- Verification, resend/create and unverified-account cleanup use the account row as the consistent serialization point.
- The verification screen exposes **Resend verification email** after signup and after login redirects an unverified account to `/verify`.
- The UI uses the existing typed transport method and Pinia auth store action, provides loading/success/error states, disables conflicting verification actions while sending, and clears old digits after a successful resend.
- English and French messages were added.

## Verification record

- User-run `cd server && cargo test`: **46 passed, 0 failed**.
- The user confirmed applying migration `20261210193000_one_pending_email_verification_per_user.sql` locally.
- End-to-end resend verification is intentionally deferred until later, as requested.
- The latest client UI changes have not yet been verified with `cd client && npm run build`; the previously reported successful build predates these changes.
- The production Resend adapter now maps connectivity/timeouts and provider HTTP 408/429/5xx responses to `AppError::Unavailable` (HTTP 503); permanent 4xx, parse and unexpected SDK errors remain `AppError::Internal` (HTTP 500). Three focused mapping tests were added, but have not yet been run by the user.
- Repository formatting remains deferred to the planned formatting pass.
- Do not merge PR #7 without explicit approval.

## Signup and verification failure matrix — source inspection

This is an inspection result, not a new recovery implementation.

| Boundary | State already committed / side effect | Failure or retry behavior | Existing recovery and residual risk |
|---|---|---|---|
| Password hashing and request validation | No account or event state has been written. | A retry starts cleanly. | No cross-store recovery needed. |
| Insert into `user_credentials` | A successful insert is its own database statement; it is not in the later CQRS operation's transaction. | A normal rejected insert returns an error. A connection failure around commit can leave the caller uncertain whether the insert took effect; signup has no idempotency key. | A later retry may receive `EMAIL_EXISTS`. Login can establish whether the credentials are usable, but signup itself does not resume an earlier attempt. |
| `RegisterUser` CQRS command | The credentials row already exists. The command writes the `UserRegistered` event before query processors run. | If CQRS execution returns an error, `AuthApp::signup` attempts to delete the credentials row, then returns the original CQRS error. | If that compensating delete fails, it is only logged at critical level and the credentials row remains. The credentials delete does not delete rows from `events` or `user_views`; those tables have no FK to `user_credentials`. CQRS query dispatch is after event persistence and has an infallible dispatch interface; the default `GenericQuery` has no configured error handler in this composition, so a projection failure is not a reliable signup rollback signal. |
| Create pending verification row | Credentials and `UserRegistered` event are already present. Pending-code creation is a separate transaction. | If lookup/insert/commit fails before a pending row exists, signup returns an error while the unverified account and registration event remain. | On a later login, `handle_unverified_login_attempt` treats a missing pending row as an orphan and deletes the inactive credentials/verification rows. It does not remove the event stream or user view. A second registration with the same email can therefore encounter a stale `user_views` email uniqueness conflict during projection. No tracked scheduled cleanup worker was found in the repository tree; the 72-hour cleanup is referenced by a comment but is not implemented in the inspected source. |
| Send initial verification email | Credentials, registration event and pending-code hash/expiry are committed before the provider call. The raw code is not stored in the verification table. | Provider failure is returned from signup after those writes. Retrying signup returns `EMAIL_EXISTS`; the signup screen does not route to verification on this error. | The user can log in with the created credentials; the unverified-login response includes the user ID and routes to `/verify`, where the new resend action can rotate and send another code. This is a recovery path, but the failed signup response does not explain it. Production `ResendEmailSender` now maps network connectivity/timeouts and provider HTTP 408/429/5xx to `AppError::Unavailable` (HTTP 503). Permanent 4xx, malformed responses and unexpected SDK errors remain `AppError::Internal` (HTTP 500). Development uses the console sender and does not exercise provider failure. |
| Verify code and activate credentials | `verify_and_activate_user` atomically marks the code used and sets `user_credentials.is_account_active=true` in one PostgreSQL transaction. | After this commits, a later failure cannot make the same code reusable. `AuthApp::verify_email` next reads the account and appends `EmailVerified` to the user event stream. | If that CQRS append fails, the HTTP verification request fails even though the account is active and the code is consumed. Login can still succeed from the credentials table, but the user event stream and identity projection can remain unverified and the profile-initialization saga will not have received the event. There is no repair/reconciliation path in the inspected signup/auth flow. |
| Initialize client profile from `EmailVerified` | The `EmailVerified` event has already been committed. CQRS dispatch then invokes the email-verification saga. | The saga attempts `InitializeProfile` on the separate client-profile aggregate. | The saga only logs an error and returns; it does not persist retry state. The verification request can still proceed to session creation with a missing client-profile aggregate. No retry worker or reconciliation process was found in the tracked source tree. |
| Open session after verification | Account activation, `EmailVerified`, and the profile saga attempt have already happened. | Redis session creation can fail after verification is complete. | The code is already consumed, but the active user can sign in again; this is recoverable through login and does not require resending verification. |

### Design conclusions

1. The current resend UI provides a usable recovery for the specific case where the pending code was committed but the email provider failed.
2. Signup is not idempotent across its writes. It creates a new user ID per request, commits credentials separately from the event stream, and only compensates the credentials row when the CQRS call reports an error.
3. The most serious downstream split is verification activation in PostgreSQL followed by a separate `EmailVerified` event append, followed by a best-effort profile-initialization saga. The code may be consumed and the account active while the event stream/profile remain incomplete.
4. The missing-pending-code login cleanup assumes missing verification state means an expired/orphaned registration. It cannot distinguish that case from a signup interrupted by a transient database failure. Its delete operation also leaves event-store and projection data behind.
5. A durable recovery design needs explicit registration/verification progress and retryable side effects. A transactional outbox is one candidate, but its transaction boundary must be designed around the existing CQRS event store rather than assumed to be atomic merely because both use PostgreSQL.

## Provider error classification follow-up

The previous blanket mapping of every Resend SDK error to `AppError::Internal` contradicted the `EmailSender` port contract. The production adapter now distinguishes temporary connectivity/timeouts, HTTP 408/429 and provider 5xx from permanent 4xx and unexpected responses. Focused status-classification tests were added; user-run server tests are still needed to verify this latest change. This does not add a delivery queue or retry worker.

## Next bounded task — choose and design the first recovery slice

Do not implement a broad signup saga yet. The first design slice should address the verified, user-visible gap: after signup has created an account but verification email delivery fails, the user should be directed to a reliable resend path without being told to repeat signup. Separately, design how the PostgreSQL activation and `EmailVerified` event can recover after a partial failure.

Keep these as explicit design decisions before touching event names, aggregate semantics, cleanup policy, or persistence contracts.

## Explicit exclusions

- Do not add resend cooldown/rate limits until product/security policy is defined.
- Do not add an email outbox/worker or signup compensation as part of the resend UI change.
- Do not change existing CQRS events or aggregate semantics without an explicit design decision.
- No GitHub Actions workflow by default.
- No PR merge without explicit approval.
