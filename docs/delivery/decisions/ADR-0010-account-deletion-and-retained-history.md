# ADR-0010 — Account deletion and retained history

- **Status:** Proposed — implementation is present on PR #25 and locally verified at `5503f03`; product/privacy review is pending
- **Date:** 2026-12-30
- **Decision owners:** Product owner / engineering
- **Scope:** Non-owner account deletion across identity, BarberProfile, shop memberships, branch assignments, notifications, sessions and saved avatar assets
- **Related:** ADR-0003, ADR-0008, ADR-0009

## Context

A Barberaus account can own a BarberProfile and participate in multiple shops as an ordinary barber or manager. Deleting credentials directly would bypass Shop aggregate lifecycle rules, leave active assignments or manager grants behind, break notification recipient rules, and destroy history that shop operators still need.

The account-deletion flow must also survive a client disconnect, an expired access token or a transient database/Redis failure. A shop owner cannot be deleted while the account remains the authoritative owner of a shop.

## Proposed decision implemented on PR #25

### Eligibility and endpoint

- Expose authenticated `DELETE /api/v1/me/account`.
- A non-owner account can request deletion. The account is marked pending and deactivated before any relationship cleanup begins.
- An account that still owns a shop receives HTTP 409 `ACCOUNT_OWNS_SHOP`; ownership must be transferred before deletion can start. This also blocks deletion for a closed shop whose owner pointer has not been resolved.
- Completion returns HTTP 204 and clears the refresh cookie. Repeated DELETE requests are safe and resume or confirm the same deletion.

### Resumable saga and session invalidation

- `user_credentials.deletion_requested_at` marks an in-progress deletion; `deleted_at` marks the retained tombstone.
- Protected API requests fail closed while deletion is pending or completed, except the DELETE retry route. Refresh and workspace switching also reject the account.
- Redis receives a permanent account-deletion marker checked atomically by session creation and workspace switching; existing refresh credentials are removed. The database deletion flag remains the authoritative fallback if Redis is unavailable.
- A background worker scans pending deletions every 30 seconds and retries them, so an interrupted request is not dependent on the initiating client remaining online.
- Database triggers serialize account deletion against concurrent shop, membership, barber-profile and domain-event writes. They reject new Shop events referencing a pending/deleted account while permitting only the three relationship-exit events needed to finish deletion.

### Shop relationship transitions and notifications

- Active barber memberships leave through `ShopCommand::LeaveShop`. The existing Shop aggregate terminates the membership, ends branch assignments and manager grants, and cancels pending ownership-transfer work associated with that membership.
- Pending barber join requests are withdrawn; pending shop invitations are declined. These are Shop aggregate transitions, not direct row edits.
- Existing Shop projection notifications are reused: voluntary membership departure notifies remaining owners and active managers (`shop_member_left`); join-request withdrawal notifies the owner and active managers (`shop_join_request_withdrawn`); invitation decline notifies the original inviter.
- The account's own notification inbox is deleted at finalization. Notifications retained for other recipients have the deleted account's direct UUID reference replaced with the nil UUID.

### Retained history, pseudonymization and external assets

- Historical membership, assignment, transfer and shop-audit records remain. Direct relational actor references are nulled and queryable audit payloads are scrubbed.
- The BarberProfile is retained as a neutral, unlisted `Deleted account` profile with no owned account, specialties, profile image or mobile coverage. It is not eligible for discovery or ownership lookup.
- User identity and client-profile event payloads are pseudonymized while event chronology and event variants are retained. Retained Shop event envelopes continue to contain pseudonymous UUID references; they are not treated as a source of directly identifying profile information.
- Saved avatar assets are moved to the existing durable avatar-cleanup outbox. Remote Cloudinary deletion remains asynchronous and retryable.
- The account credential row is retained as an anonymized tombstone rather than hard-deleted. This keeps access-token checks fail-closed and preserves the unique identity anchor for historical records.

## Alternatives considered

1. **Hard-delete the credential row immediately.** Rejected: foreign keys and event history would either be lost or force destructive cascades; asynchronous cleanup and resumability would be harder to guarantee.
2. **Perform all cleanup in one client request without a recovery worker.** Rejected: a client disconnect or process failure could leave partially cleaned relationships and a permanently blocked account.
3. **Automatically transfer shop ownership during account deletion.** Rejected: changing business ownership is a separate, explicit two-party decision.
4. **Delete or erase all historical shop records.** Rejected for this B2 implementation: membership, assignment and audit history must remain available to authorized shop operators, subject to the final retention/privacy policy.

## Consequences and open review items

- The implementation is proposed, not yet product-approved as a privacy/retention policy. The product owner must review the tombstone, pseudonymous Shop event references, avatar metadata retention and operational recovery behavior before release.
- This PR does not add a separate “account deleted” notification. Existing Shop lifecycle notifications communicate the resulting relationship transitions to remaining owners/managers.
- The new account-deletion PostgreSQL/PostGIS E2E tests are ignored by default. The service-level E2E also requires an isolated disposable Redis instance via `TEST_REDIS_URL`.
- The selected-shop tenant-context and cross-tenant authorization work in ADR-0008 remains a separate B2 backend acceptance prerequisite.

## Evidence and local verification

Implementation locations:
- `server/src/application/services/account_deletion.rs`
- `server/src/infrastructure/persistence/pg_account_deletion_repository.rs`
- `server/migrations/20261230213000_b2_account_deletion.sql`
- `server/migrations/20261230230000_b2_account_deletion_shop_event_guard.sql`
- `server/migrations/20261230231500_b2_account_deletion_serialized_guards.sql`
- `server/src/infrastructure/persistence/pg_account_deletion_repository_e2e.rs`

User-reported local verification at code commit `5503f03bce668bd0e3cacd7bcfa5e702b4ad7247` (2026-12-30):

- `cargo test -- --quiet`: **182 passed, 0 failed, 10 ignored** (192 discovered).
- `cargo test account_deletion -- --ignored --nocapture`: **4 passed, 0 failed** (188 filtered out). This exercised all four ignored account-deletion E2Es, including the ShopApp relationship-exit/notification scenario backed by Redis.
- The Cargo run emitted the existing non-fatal dead-code warning for `AccessError::TenantContextRequired` and `MembershipNotFound`; no test failures were reported.
- `cargo fmt --check` and a standalone `cargo test --no-run` were not included in the reported commands; `cargo test` compiled the test binary before execution.

The four ignored E2Es require a dedicated PostgreSQL/PostGIS `TEST_DATABASE_URL`; the ShopApp/Redis scenario additionally requires an isolated disposable `TEST_REDIS_URL`. Never use a shared development or production Redis instance. These are user-reported local results, not CI results.
