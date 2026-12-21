# CQRS and Event Sourcing

## Current implementation

The backend uses cqrs-es 0.5 and postgres-es 0.5.

- UserAccountAggregate handles account registration and email verification only.
- ClientProfileAggregate handles client-profile initialization, avatar changes, style-preference additions and barber follows.
- Client-profile initialization after email verification is driven by the durable verification-recovery workflow.
- User-account and client-profile events are persisted in PostgreSQL. Their JSONB read projections use AccountView and the shared account_views table, keyed by account ID.
- BarberProfileAggregate owns the barber identity and profile lifecycle. Its event stream is keyed by barber_id, and the initial BarberProfileCreated event records owner account, normalized display name, specialty keys, initial listing state and creation time.
- barber_profiles is the normalized read/write projection of BarberProfileAggregate, not an independent write model. user_id is NOT NULL and UNIQUE; accountless/manual directory profiles are not supported.
- Barber profile IDs are deterministic UUIDv5 values derived from the owning user ID, so retries and concurrent onboarding requests for one account address the same stream.
- barber_profile_audit_events is an ordered audit projection of the same immutable BarberProfile event stream. Profile rows and audit rows are updated in one transaction.
- ShopAggregate stores one event stream per shop_id. It owns shop publication, public-visibility preference, reversible closure, branch membership, invitations, manager grants, ownership transfers and barber-to-branch assignments. Assignment events reference the existing membership and branch; they are not duplicated in BarberProfileAggregate.
- `ShopPublished`, `ShopPublicVisibilityChanged`, `ShopClosed` and `ShopReopened` persist the lifecycle separately from the mutable projection. Closure records the prior draft/published state, and reopening restores it. Public visibility is an independent preference: draft and closed shops remain unavailable regardless of that preference.
- A custom Query<ShopAggregate> projects committed events atomically into normalized shop, membership, branch and audit rows, plus the existing PostGIS locations table. The shop lifecycle reuses existing `status`, `public_visibility_enabled` and `closed_at` columns; no migration is required for these events.
- ShopApp calls the shared BarberProfileApp for profile ownership and barber_id-to-account resolution. ShopAggregate remains authoritative for shop lifecycle, branch, membership, invitation, manager-grant, ownership-transfer and barber-to-branch assignment state. Assignment events reference the active shop membership and branch; public barber identity is resolved through the member's owned BarberProfile projection.
- Shop publication is not the same as discovery eligibility. Public discovery must also require enabled visibility, a confirmed active branch and at least one barber with active membership, an approved active assignment to that branch and a listed public profile. The lifecycle commands do not yet implement this discovery query; it is part of the later unified shop/mobile discovery work.

## GenericQuery versus custom Query

Use GenericQuery with PostgresViewRepository for serialized materialized views such as AccountView. This is the standard adapter for a ViewRepository and one view record.

The shop projection has different requirements: one shop event updates multiple normalized relational tables and may insert/update PostGIS data in the same transaction. A custom cqrs_es::Query<ShopAggregate> is appropriate.

The barber profile projection also uses a custom Query. One profile event must update the canonical barber_profiles row and its separate audit timeline atomically. A serialized JSONB view would be less useful for current discovery, ownership resolution and future relational joins.

Both custom query dispatch contracts return (). Projection failures therefore cannot be returned directly through aggregate command execution. The profile and shop application paths explicitly verify/replay their projections before relying on the results. Replay is ordered, idempotent and guarded by per-aggregate advisory transaction locks. This is retry-on-access recovery, not a durable background retry queue. Add failure tracking or another explicit repair mechanism before production acceptance.

## Event compatibility and database lifecycle

The development database is disposable and can be recreated from empty migrations. The legacy BarberProfileEnabled account event, its command and account-level barber boolean were removed; ownership is now represented by the non-null barber_profiles.user_id relation and the BarberProfileAggregate stream.

The profile migration no longer backfills manually provisioned/accountless profiles from the retired account flag or legacy location scaffold. The new aggregate is the source of truth for every profile created through the application. Reset the disposable development database and apply the complete updated migration sequence before local verification.

Do not apply this cleanup to a shared or production event store without an explicit event migration/upcasting strategy. Persisted event names and payloads are contracts whenever existing event data must remain readable.

## Rules for changes

1. Read aggregates and existing commands/events before changing behavior.
2. Keep domain invariants in the domain/application boundary; do not trust client-supplied owner IDs or roles.
3. Treat persisted event names and payloads as contracts; assess compatibility before changing them.
4. Do not mutate a read projection directly to implement a domain operation.
5. Make projections deterministic and safe to replay.
6. Test duplicate, ordering, replay and partial-failure cases where relevant.
7. Ensure saga/outbox failures are observable and have a deliberate retry/recovery strategy.
8. Verify read-model ownership and authorization at query boundaries.
9. Keep aggregate boundaries aligned with ownership: profile facts in BarberProfileAggregate; shop membership, invitations, managers, branches and assignments in ShopAggregate.

## Projection consistency

Projection ownership follows the identity of the thing being projected. An account view is keyed by account ID; a barber profile and its event stream are keyed by barber_id; a shop is keyed by shop_id; and an appointment is keyed by appointment ID. Similar concepts do not make these identities interchangeable.

The profile-completion score is advisory and must not be used as an authorization or readiness gate. Publish, discoverability and future bookability are explicit domain states/conditions.
