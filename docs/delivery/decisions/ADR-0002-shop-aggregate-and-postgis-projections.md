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

This is not the full B2 workflow. The barber join-request workflow is implemented and locally verified. Shop invitations, recipient inbox, invitee acceptance and decline are implemented on the branch and await local verification. Manager authority, ownership transfer, barber-to-branch assignments, publication/eligibility, mobile coverage and combined discovery remain later B2 implementation tasks.

## Projection ordering and recovery

The CQRS query interface does not return projection errors to the command caller. The projection continues to use a per-shop transaction-scoped advisory lock and bounded retries for event-sequence gaps.

The B2.1 application layer now compares the event-store stream head (`events`) with the projection head (`shop_audit_events`) before and after shop commands. When counts/sequences differ, it loads the stream and replays the events in order. Projection writes are idempotent by `(shop_id, event_sequence)`: already-projected sequences are skipped, while a missing sequence before a later projected event is treated as a gap. This enables retry-on-access recovery after a failed projection or process restart; it is not a continuously running worker or durable retry queue.

Shop creation now requires an owner-scoped UUID `Idempotency-Key`. Deterministic namespaced UUIDs are derived for the shop, initial owner membership, first branch and location. An identical retry finds the original `ShopCreated` event, repairs its projection and returns the original IDs; a different payload with the same key returns a conflict. Branch add/deactivate/reactivate also verify that the event stream and projection are aligned before returning success.

A persistent projection failure can still leave a committed event without a relational read model until a retry or later command for that aggregate repairs it. Do not treat this as production-hardened recovery; a dedicated durable retry worker/outbox may be considered only if operational requirements justify it.
## Verification evidence

The user verified the B2 feature branch at `24ed7cd357d4b0e4f50010176ce145d9775e75ac` on 2026-12-19:

- Regular `cargo test`: **111 passed, 0 failed, 1 ignored**.
- Dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records`: **1 passed, 0 failed**.

The E2E applies the complete migration sequence, exercises shop creation and branch add/deactivate/reactivate through `ShopApp`, injects and recovers a failed projection, and verifies stable IDs and idempotency behavior. It now also covers barber join-request submission, owner approval/rejection, applicant withdrawal, pending-list owner filtering, duplicate pending-request rejection and rejection of an account without an owned barber profile.

The test build reports non-failing dead-code warnings for currently unused application error/resource variants. No client build or device-level verification is claimed by these server-side test results.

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
- Persisted manager authorization and branch-assignment authorization must be added before enabling manager operations or branch assignments. Owner-issued shop invitations and invitee responses are implemented in the current B2.2 slice.
- The existing map/location provider decisions are recorded separately in [ADR-0001](ADR-0001-maplibre-and-credit-aware-vector-tiles.md).
- The complete migration sequence through the first join-request workflow was verified at branch HEAD `24ed7cd357d4b0e4f50010176ce145d9775e75ac`: regular Cargo suite **111 passed, 0 failed, 1 ignored**; dedicated E2E **1 passed, 0 failed**. The later invitation and recipient-inbox changes, including migration `20261220120000_b2_shop_invitation_inbox_index.sql`, are implemented but have not yet been run locally.

## Evidence

- `server/src/domain/shop/aggregate.rs`
- `server/src/domain/shop/events.rs`
- `server/src/infrastructure/persistence/pg_shop_projection.rs`
- `server/src/application/shop_app.rs`
- `server/migrations/20261218190000_b2_shop_foundation.sql`
- `server/migrations/20261219100000_b2_membership_lifecycle.sql`
- `server/migrations/20261220120000_b2_shop_invitation_inbox_index.sql`
- [CQRS and event-sourcing architecture](../../architecture/cqrs-event-sourcing.md)
- [Database architecture](../../architecture/database.md)
