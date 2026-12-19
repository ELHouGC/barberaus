# ADR-0002 — Shop lifecycle aggregate and normalized spatial projections

- Status: Proposed implementation baseline
- Date: 2026-12-18
- Decision owners: Product owner / engineering

## Context

B2 introduces shared shops, a lifecycle with ownership and membership rules, and physical shop branches. Shop creation and later branch changes need auditable state transitions, while discovery and map queries need normalized relational records and PostGIS locations.

The existing backend already uses `cqrs-es` aggregates and PostgreSQL event storage for user and client-profile lifecycles. Their simple serialized materialized views use `GenericQuery` with `PostgresViewRepository`. The existing `locations` table is the canonical spatial point store. Shop and branch data must remain outside `account_views`.

## Proposed direction

1. Use one `ShopAggregate` event stream per `shop_id` for shop and branch lifecycle commands.
2. Persist shop domain events through the existing `cqrs-es` / `postgres-es` infrastructure.
3. Project committed events into normalized PostgreSQL tables:
   - `shops` — shop identity and owner relationship;
   - `shop_memberships` — membership lifecycle history and member relationship;
   - `shop_branches` — branch identity, name, status and canonical `location_id`;
   - `shop_audit_events` — ordered operational/audit projection of the event stream.
4. Store branch points in the existing application PostGIS `locations` table. One branch references one canonical location; the branch does not copy geography into member/profile rows.
5. Keep authorization/domain invariants in the aggregate and application layer; HTTP handlers validate/extract request data only. Repositories own SQL reads and projection persistence.

The shop projection deliberately implements `cqrs_es::Query<ShopAggregate>` directly instead of using `GenericQuery`. It must atomically maintain multiple normalized relational tables and the PostGIS location row from a single event. `GenericQuery` with `PostgresViewRepository` is the right fit for serialized `ViewRepository` read models such as `AccountView`; it provides no demonstrated performance benefit for this multi-table spatial projection.

## Initial implementation boundary

The first B2 slice currently implements:
- Private draft shop creation with an initial owner membership and one explicitly confirmed branch.
- Owner-only add-branch, deactivate-branch and reactivate-branch commands/endpoints.
- Listing shops for which the authenticated account has an active membership.
- Database constraints for shop ownership linkage, retained membership rows, unique branch display names within a shop, and one canonical location per branch.

This is not the full B2 workflow. Join requests/invitations, manager authority, ownership transfer, barber-to-branch assignments, publication/eligibility, mobile coverage, and combined discovery remain later B2 implementation tasks.

## Projection ordering and recovery

The CQRS query interface does not return projection errors to the command caller. The current implementation therefore logs projection failures, serializes projection writes per shop with a transaction-scoped advisory lock, retries short-lived event-sequence gaps, and checks the shop read projection before returning successful shop creation.

This is only a first concurrency guard, not a complete durable projection-recovery mechanism. Before production acceptance, design and test recovery for persistent projection failures, process restarts, and event replay; a committed event must not become permanently invisible because a projection write failed. The branch mutation endpoints currently return after event execution without confirming the relational projection. Shop creation checks the projection after the event commit, but if that check fails the API can return an error while the event stream exists; a client retry creates a new `shop_id` and may create a duplicate shop. Add command idempotency or recovery of the already-created aggregate, plus projection confirmation for branch mutations, before production acceptance.

## Verification evidence

A dedicated PostgreSQL/PostGIS E2E test was run successfully on the B2.1 feature branch (user-reported: 1 passed, 0 failed). It applies the migration sequence, executes shop creation and branch add/deactivate/reactivate commands through the PostgreSQL event store and custom CQRS query, then verifies the normalized shop/owner-membership/branch/audit rows and the stored WGS84 PostGIS coordinates.

The test injects a failure at the final `shop_audit_events` insert for a second `ShopCreated` event. The event-store event remains committed, while the projection transaction leaves no shop, membership, branch, location or audit rows. This verifies per-event projection transaction atomicity and exposes the remaining recovery gap: the current implementation does not automatically replay the committed event after a persistent projection failure.

## Data and lifecycle constraints

- The current development database is disposable; the new schema is validated from an empty database. This does not apply to shared or production databases.
- Membership history is retained as state transitions. Account deletion must first terminate non-owner memberships and null historical user references; the owner FK intentionally prevents deleting an account that still owns a shop.
- Hard branch deletion and Support-assisted closed-shop owner resolution remain deferred until the future Backoffice exists. Ordinary branch deactivation is reversible.
- The owner membership is stored separately from owner identity so a later accepted transfer can change the owner to an existing active member without creating a second shop.

## Alternatives considered

- **Direct CRUD without an aggregate:** less ceremony initially, but duplicates business invariants across handlers/services and gives no append-only shop lifecycle event stream. Not selected for this first design because the existing backend has an event-sourced domain boundary.
- **Put shop data in `account_views`:** rejected because shops are shared business resources with multiple members, branches and spatial query needs; account/client projections must remain account-scoped.
- **Use the legacy `user_shop_memberships` table:** not selected. Its early auth-migration shape is a tenant-id/role/is-active scaffold; it does not express the approved shop IDs, membership lifecycle, ownership relation, or branch model. It remains untouched pending a dedicated legacy-use audit.
- **Use duplicate coordinates on every barber profile:** rejected because a physical branch is shared and needs one canonical PostGIS location.

## Consequences and follow-up

- Discovery must query shop branches through `shop_branches → locations` and barber assignments; direct `barber_location_assignments` is not by itself the new shop relationship.
- Membership and branch-assignment authorization must be added before inviting/accepting/assigning users.
- The existing map/location provider decisions are recorded separately in [ADR-0001](ADR-0001-maplibre-and-credit-aware-vector-tiles.md).
- The PostgreSQL/PostGIS projection E2E test and clean migration sequence have been verified on a dedicated test database. Implement safe projection replay/repair, create-command idempotency and branch mutation projection confirmation before expanding B2.
- Revisit this ADR after the first local migration, full Cargo test, and PostGIS integration test review.

## Evidence

- `server/src/domain/shop/aggregate.rs`
- `server/src/domain/shop/events.rs`
- `server/src/infrastructure/persistence/pg_shop_projection.rs`
- `server/src/application/shop_app.rs`
- `server/migrations/20261218190000_b2_shop_foundation.sql`
- [CQRS and event-sourcing architecture](../../architecture/cqrs-event-sourcing.md)
- [Database architecture](../../architecture/database.md)
