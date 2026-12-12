# Specification — Authentication

**Status:** Current implementation documented; UX/policy details may require confirmation.

## Current API behavior

The existing server exposes signup, login, email verification, resend-verification, session refresh, and logout routes under the API version prefix.

The server README documents:
- Signup accepts email, password, full name, date of birth, and gender.
- Passwords are hashed using Argon2.
- Email verification codes are stored as hashes and have an expiry.
- Development email delivery uses a console adapter.
- Production email delivery uses Resend.
- Login rejects unverified accounts.
- Access tokens are JWTs.
- Refresh sessions are stored/managed through Redis.
- The refresh credential is transported using a cookie or supported refresh-token header.
- Logout blacklists the access token and terminates the Redis refresh session.

## Client behavior

The client README documents:
- Access token held in memory.
- Refresh attempt at startup.
- HttpOnly refresh cookie transport.
- Single-flight refresh for concurrent unauthorized requests, with a single retry.
- Local session state cleared on logout.

## Verification resend semantics

- Signup preparation is idempotent: an existing, unexpired pending code is left unchanged and is not emailed again automatically.
- An explicit resend request is a distinct action: it must rotate the pending code and send the new code to the email address stored for that account. It must not report success without a provider send.
- Verification must atomically consume the exact code hash that was checked. If a concurrent resend rotates the hash first, the older code must fail.
- A resend rotation is compare-and-swap against the token hash observed by that request. Concurrent requests based on the same old hash cannot both rotate and send separate codes; the losing request must not report success.
- A conditional insert and a partial unique index enforce at most one pending verification per user. When migrating existing data, retain the newest pending row and invalidate older duplicate pending codes.
- Verification, resend rotation, and pending-code creation lock the account row first so verification cannot activate an account while a resend creates or rotates a code.
- The verification screen exposes an explicit resend action for both signup and unverified-login entry paths. It calls the existing resend endpoint with the user ID, disables both auth actions while the request is in flight, clears any previously entered code after a successful resend, and shows success/error feedback.
- Resend cooldown/rate-limit policy is still pending product/security definition; this concurrency protection is not a substitute for abuse controls.
- The production Resend adapter maps connectivity/timeouts and provider HTTP 408/429/5xx responses to the email-provider unavailable contract (HTTP 503). Permanent 4xx and unexpected/parse failures remain internal errors (HTTP 500); provider details are not exposed to clients.
- An email-provider outage during signup is exposed as the public problem code `EMAIL_DELIVERY_UNAVAILABLE` (HTTP 503); other unavailable dependencies retain the generic `SERVICE_UNAVAILABLE` code. This distinction is used only to select a safe recovery path and does not expose provider details.
- When signup receives `EMAIL_DELIVERY_UNAVAILABLE`, the account and pending verification record have already been created. The signup screen explains this and offers sign-in with the submitted email prefilled. Login then uses the existing unverified-account redirect to reach the verification screen and its resend action. Generic service-unavailable errors do not display this recovery message.
- Durable provider delivery for verification-code emails (transactional outbox/retry) remains separate from this recovery worker. A provider failure after token rotation can leave the newly persisted code unsent until the user retries.

## Verification activation recovery

- Code consumption, `user_credentials.is_account_active=true`, and insertion of a `complete_email_verification` recovery job commit in one PostgreSQL transaction.
- The outbox uses a unique `(message_type, user_id)` key and a versioned payload. It stores no password, raw verification code, or email address.
- A background worker claims due work with `FOR UPDATE SKIP LOCKED` and a unique lease token. Expired leases are reclaimable after process crashes.
- The worker executes idempotent `EnsureEmailVerified` and `EnsureProfileInitialized` commands. They append the existing `EmailVerified` and `ClientProfileInitialized` events only when the aggregate does not already contain the intended state. Existing strict commands remain unchanged.
- After the event commands, the worker verifies both required sections of the shared `user_views` projection. If a required section is missing, it replays only that aggregate's event stream through the existing `UnifiedUserView` query. Query and replay failures are logged and keep the job retryable.
- Completed jobs remain in the table for deduplication and audit. Failed attempts store a bounded error string and are retried with exponential backoff, starting at 2 seconds and capped at 15 minutes. There is no automatic dead-letter limit in this first version.
- Verification HTTP success is based on the durable activation/outbox transaction, not on downstream projection completion. The request makes one best-effort processing attempt; the worker continues independently if that attempt fails.
- Existing active accounts are backfilled into the outbox by the migration so accounts stranded by the old best-effort saga can be repaired after deployment.
- The former `EmailVerificationSaga` is removed. There is one explicit post-activation orchestration path: the recovery service.
- The client routes authenticated users whose profile projection is not ready to a pending setup screen. It rechecks the profile periodically and can be safely closed while the server-side job remains durable.

## Requirements for V1

- Server owns credential validation, account state, token creation, refresh rotation, and logout.
- Client must not store passwords or verification codes persistently.
- Authenticated requests must use the existing transport and server authorization middleware.
- Errors must not disclose whether a particular email/password combination exists.
- Session and cookie behavior must be consistent between create, refresh, and clear operations.
- Native Android/iOS networking and cookie behavior must be tested, not inferred from browser behavior.

## Known implementation follow-up

The current refresh-cookie helper sets SameSite=Strict when creating a cookie but SameSite=Lax when clearing it. The create cookie does not set Secure, while comments near the code describe it as secure. Resolve this deliberately with tests for development and production origins before release.

## Pending product/security decisions

- Final minimum-age and registration-field policy.
- Verification-code resend rate limits and UX.
- Session lifetime and refresh rotation policy.
- Device/session management expectations.
- Account recovery and account deletion flows.
