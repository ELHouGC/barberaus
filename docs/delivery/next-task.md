# Next Task — A1 Explicit Email Verification Resend

**Current branch:** `fix/a1-resend-verification`  
**Status:** PR #6 was squash-merged into `main` as `122988ea370754db1031c7735a05744b4a7f3d73`. A0 is closed. The A1 resend implementation now includes conditional token-hash rotation, guarded pending-row creation, a one-pending-code database invariant, and aligned account-row locking. User-run tests and migration verification on the latest head are still required before merge.

## A0 closure

- PR #6 is merged; `main` contains the semantic-style projection deduplication fix and A0 verification record.
- User-reported server tests on the PR #6 branch: 41 passed, 0 failed.
- User-reported client production build on the latest PR #6 head: plugin Rollup passed, Vite transformed 142 modules, production build passed.
- Local Nominatim health and a representative Algeria reverse lookup were verified by the user.
- Authenticated `GET /api/v1/me/profile` returned an initialized profile with the persisted avatar/crop metadata.
- Profile initialization is performed by the email-verification saga before onboarding. It is separate from the one-time onboarding exit/navigation rule.

## First A1 slice — make explicit resend actually send

### Defect found on main

`AuthApp::resend_verification` called `prepare_for_verification`. That method intentionally returns without sending when a valid pending code exists, which is correct for idempotent signup preparation but incorrect for an explicit resend request. The endpoint could therefore return “resent successfully” without sending any email.

### Changes on this branch

- Add a dedicated `resend_for_verification` service operation. It rotates and sends a new code when a pending record exists, even if the previous code has not expired. If no pending record exists, it creates one and sends its code.
- Route the explicit resend endpoint through the new operation and continue to use the email address read from the stored account record.
- Make `replace_pending_verification` compare-and-swap against the exact token hash observed by the caller. Concurrent resends based on the same stale hash cannot both rotate and send.
- Make pending-code creation conditional on an inactive account and the absence of another pending row. Signup preparation remains idempotent if another request creates the row first.
- Add a partial unique index enforcing one pending verification per user. The migration keeps the newest pending row if older data contains duplicates.
- Serialize verification, resend rotation, pending-code creation, and unverified-account cleanup with the account row locked first. Verification still consumes only the exact hash checked by the service.
- Add service tests for regular rotation, absent-row creation, a stale concurrent rotation, a competing pending-row creation, and signup preparation's no-resend behavior.

### Verification still required

1. Apply the new migration `20261210193000_one_pending_email_verification_per_user.sql` to the local database; verify the partial unique index is present.
2. From `server`, run `rustfmt --check --edition 2024` against the four changed Rust files (`src/application/auth_app.rs`, `src/application/ports/email_verification_repository.rs`, `src/application/services/email_verification.rs`, and `src/infrastructure/persistence/pg_email_verification_repository.rs`), then run `cargo test`. The repository's existing full-crate `cargo fmt --check` also reports formatting drift in three unrelated profile files on `main`; keep those files out of this PR.
3. Confirm all `EmailVerificationRepo` implementations/call sites compile against the changed port and inspect the final diff.
4. Review the PR. Do not merge without explicit approval.

### Deliberately excluded from this slice

- Rate limiting/cooldown: the product/security policy is not yet defined.
- Transactional email outbox or durable delivery retries: requires a separate persistence and worker design. A provider failure after rotating the DB hash means the previous code is invalid and the user must retry resend.
- Signup compensation across PostgreSQL and the event store: separate multi-store recovery work.
- Unverified-account expiry/cleanup scheduling: verify whether the documented 72-hour cleanup worker exists before relying on it.
- Refresh-token atomic rotation and cookie policy: separate session-hardening tasks.

## Remaining A1 sequence

Continue one bounded task at a time, starting with the user's local verification of the resend fix. Next inspect signup's PostgreSQL/CQRS/email failure matrix and design recoverable compensation/outbox semantics before changing the cross-store workflow.

## Working rules

Inspect real source and contracts first. Preserve current API and CQRS contracts unless a change is required and reviewed. No GitHub Actions CI by default. Keep completed implementation separate from user-run verification. Do not merge without explicit product-owner approval.
