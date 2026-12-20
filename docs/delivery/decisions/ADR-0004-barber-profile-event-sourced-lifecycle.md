# ADR-0004 — Barber profile ownership and event-sourced lifecycle

- Status: Accepted
- Date: 2026-12-20
- Decision owners: Product owner / engineering

## Context

The initial owned-barber onboarding shipped in PR #23 through a direct PostgreSQL insert in BarberProfileRepository. This made barber_profiles canonical for reads, but there was no BarberProfileAggregate, no source event for onboarding, and no retained profile lifecycle history. The same schema also allowed user_id to be null for manually provisioned directory profiles.

That split is no longer required. Barberaus barber profiles are owned by registered Barberaus accounts. Shop membership, invitation and branch relationships need to refer to a real, account-owned barber identity, and onboarding changes should be recoverable from the event stream.

The development database is disposable and will be recreated from the migration sequence. No production data or deployed event history needs to be migrated as part of this correction.

## Decision

### 1. Barber profile is its own aggregate

Introduce BarberProfileAggregate with aggregate type BarberProfile, keyed by barber_id.

- barber_id is distinct from the account's user_id.
- The initial profile ID is generated deterministically with UUIDv5 from the owning account ID. Retries and concurrent onboarding attempts for the same account therefore address the same aggregate stream.
- user_id is the required owner identity, not an optional claim or manually attached account.
- BarberProfileCreated records the barber ID, owner account, normalized display name, selected specialty keys, initial listing state and creation timestamp.
- The existing explicit onboarding Create action remains the publication decision: the creation event records is_listed = true.
- Structural invariants (non-empty display name, at least one unique specialty and valid IDs) live in the aggregate. The application validates specialty keys against the active reference catalogue before issuing the command.

The first delivered lifecycle event is BarberProfileCreated. Later profile changes, publication changes and removal must be implemented as additional aggregate commands/events; they must not be direct SQL mutations.

### 2. PostgreSQL is a projection, not the write path

Keep barber_profiles as the normalized operational/read model used by discovery, profile reads and shop integration.

- barber_profiles.user_id is NOT NULL, UNIQUE and references user_credentials(user_id).
- The database no longer supports accountless or manually provisioned barber profiles.
- The profile table is written only by the BarberProfileAggregate projection in the application path. barber_id has no database-generated default; the aggregate identity is supplied by the command.
- barber_profile_audit_events is a queryable timeline projection of the same source events. The authoritative immutable event history remains in the shared events table.
- The profile row and its audit event are written in one database transaction. Projection writes are ordered and idempotent, and application reads/writes verify or replay the projection before relying on it.

The existing specialty catalogue remains reference data; specialty selections are part of the profile-created event and the normalized projection.

### 3. Keep Barber and Shop aggregate boundaries separate

The BarberProfile aggregate owns barber identity and profile facts. The Shop aggregate owns shop-scoped relationships and authority.

- ShopApp uses the shared BarberProfileApp to resolve account-owned profiles and barber_id → owner-account references. Shop operations therefore depend on the BarberProfile projection rather than trusting a client-supplied user ID or querying a separate manual directory.
- ShopAggregate remains the source of truth for shop creation, branches, membership requests, barber invitations, manager invitations/grants, membership termination and ownership transfer.
- Do not emit duplicate shop-membership or invitation events into a barber's stream. They are shop-owned relationships and must remain atomic with the corresponding shop audit/projection transaction.
- Future barber-to-branch assignments also belong to ShopAggregate: they express a relationship between a shop membership and one of that shop's branches. Store/reference barber_id there, but do not copy assignment lifecycle into BarberProfileAggregate.
- Publication state on the barber profile is read by discovery eligibility; changing profile listing does not silently rewrite shop membership or branch assignment history.

This avoids a distributed two-aggregate transaction for an operation whose invariant is scoped to a shop.

### 4. Ownership and account deletion

- Remove nullable user_id semantics and the migration backfill that created profiles from the retired account-level barber flag.
- A barber profile must have an account owner for its entire active lifetime.
- ON DELETE RESTRICT deliberately prevents credential deletion from silently detaching a profile. The future account-deletion workflow must explicitly resolve/deactivate/remove the BarberProfile aggregate and its related shop relationships before deleting credentials.
- No production migration or event-history rewrite is implied. Recreate the disposable development database from the updated migration sequence.

## Consequences

- Initial barber onboarding is now an event-sourced command, and its source history is retained in PostgreSQL.
- Existing repository methods are read-side queries and catalogue validation only; direct profile creation SQL has been removed.
- The custom projection uses the same ordered, transactionally replayable pattern as the shop projection. Its retry-on-access repair is not a durable background retry queue.
- Shop creation, join requests, shop invitations and manager invitations use the account-owned profile service as their identity boundary, while shop events remain in the Shop aggregate.
- A dedicated PostgreSQL E2E verifies event persistence, audit projection, rollback on projection failure and replay-based recovery.

## Verification

Implementation is on feat/b2-shop-domain-foundation. Local verification is pending. Run the complete server test suite and both ignored PostgreSQL E2E tests against the disposable TEST_DATABASE_URL after recreating the database from empty migrations.

## Evidence

- server/src/domain/barber_profile/aggregate.rs
- server/src/domain/barber_profile/events.rs
- server/src/application/barber_profile_app.rs
- server/src/infrastructure/persistence/pg_barber_profile_projection.rs
- server/src/infrastructure/persistence/pg_barber_profile_repository.rs
- server/migrations/20261213000001_barber_discovery_profiles.sql
- server/src/infrastructure/persistence/barber_profile_projection_e2e.rs
- server/src/application/shop_app.rs
- server/src/domain/shop/aggregate.rs
