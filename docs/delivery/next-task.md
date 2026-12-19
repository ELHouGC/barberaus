# Delivery Handoff — B2 Work Arrangements

**Snapshot date:** 2026-12-19  
**Repository:** `ELHouGC/barberaus`  
**Latest implementation HEAD:** `8fbae02fa3fe3efbfd90df92ea437d2e7fa68553`  
**Current implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop and first-branch foundation](https://github.com/ELHouGC/barberaus/pull/25), draft  
**Merged prerequisites:** PR #22, #23 and #24  
**Current B2 slice:** shop and initial branch persistence/domain foundation  
**Implementation status:** B2.1 projection recovery, shop-create idempotency and branch projection checks are implemented on the feature branch. The user-reported 106-test suite and earlier 1-test projection E2E pass predate these latest changes; updated local verification is pending.

## Merged prerequisites

- PR #22 — canonical barber ownership, typed `active_workspace`, protected workspace switching.
- PR #23 — owned barber-profile creation, specialty catalogue and initial Barber workspace.
- PR #24 — approved product rules, worldwide geography assumptions, MapLibre/Stadia integration constraints and B2 roadmap.

The latest Android client-feed fixes on PR #23 still need focused device retesting. The earlier user-reported 100 Rust test result predates the current B2 branch and is not evidence for the new B2 code.

## B2.1 — Shop and first-branch foundation implemented on the feature branch

### Schema and persistence

- Migration: `server/migrations/20261218190000_b2_shop_foundation.sql`.
- New tables: `shops`, `shop_memberships`, `shop_branches`, `shop_audit_events`.
- Shop ownership links to its active owner membership; the owner FK prevents deleting an account while it still owns a shop.
- Membership history uses state transitions and stable membership IDs; rejoining is designed to use a new row.
- Branches have a per-shop unique display name, one canonical `locations.location_id`, and reversible active/deactivated state.
- The development database and event store are disposable. Do not backfill existing development rows or preserve the removed legacy barber-capability event. Test the full migration sequence from an empty database. This is not permission to reset shared/production data.

### Domain, application and API

- `ShopAggregate` / `ShopEvent` support private draft shop creation, initial confirmed branch, adding branches, and owner-only deactivation/reactivation.
- Shop projections write relational shop/membership/branch/audit rows and a PostGIS point into the existing `locations` table.
- `ShopApp` checks that the authenticated owner has an owned barber profile before shop creation.
- Barber capability is derived from `barber_profiles.user_id`; the obsolete account aggregate boolean, `EnableBarberProfile` command, `BarberProfileEnabled` event and account-view no-op have been removed because the development event store is disposable.
- `GenericQuery` remains appropriate for `AccountView` JSONB projections. Shops use a custom `Query<ShopAggregate>` because one event updates multiple normalized relational rows and PostGIS location in one transaction; there is no measured performance benefit to replacing it with `GenericQuery`.
- Authenticated routes currently expose shop listing/creation and branch add/deactivate/reactivate.
- Current branch commands are owner-only. Manager authorization and other membership roles/flows are not implemented yet.
- Domain and HTTP tests cover draft creation, explicit location confirmation, coordinate validation, owner authorization, branch-name uniqueness, reversible deactivation, and existing unauthenticated route behavior. Historical baseline before the recovery changes: the user reported `cargo test` **106 passed, 0 failed** after formatting at `efc09cf`, and the original PostgreSQL/PostGIS projection E2E test **1 passed, 0 failed** at `da22b40`. These results do not verify the newer replay/idempotency code or the expanded E2E scenario.

### Important implementation limitation

The custom CQRS query projection currently logs database projection failures because the CQRS query dispatch API does not propagate them back to the command. Per-shop advisory locking and bounded retry of sequence gaps reduce a concurrent ordering race, but persistent projection failure/restart recovery is not durable yet. This must be addressed and tested before production acceptance. Branch mutation response/projection consistency also needs verification.

## Immediate next task — verify projection recovery and idempotency

Implementation has been added on the feature branch but has **not yet been verified locally**.

The custom projection now exposes ordered replay and projection-head checks. Application commands compare the event-store head with the audit projection; when the projection is behind, they load and replay the event stream. The normal up-to-date path checks counts/sequence heads without loading the full event history.

Shop creation now requires a UUID `Idempotency-Key` header. The key is owner-scoped and derives stable IDs for the shop, owner membership, initial branch and location. Retrying an identical request should repair a missing projection and return the original IDs. Reusing the same key with a different payload returns `409 IDEMPOTENCY_KEY_REUSED`. Branch add/deactivate/reactivate also verify projection currency before and after executing.

Pull the latest branch and run from PowerShell:

```powershell
git pull origin feat/b2-shop-domain-foundation
cd server
cargo fmt --all
cargo test
$env:TEST_DATABASE_URL = "postgres://postgres:postgres@localhost:5432/barberaus_shop_projection_test"
cargo test shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records -- --ignored --nocapture
```

The E2E test uses an empty, dedicated PostgreSQL database with PostGIS; it applies the migrations itself. It exercises create/add/deactivate/reactivate through `ShopApp`, then verifies that a failed `ShopCreated` projection can be repaired by retrying the same ShopApp request, that repeated retries do not duplicate rows/events, and that changing the payload under the same key conflicts. Do not point it at the normal development, shared or production database.

The recovery is retry-on-access, not a background worker. Report regular Cargo tests and the updated database-backed E2E test separately. Do not add CI workflows or start B2.2 until both pass.

## Next implementation slice after B2.1 verification

**B2.1 follow-up — projection reliability and database integration checks.**

Before B2.2, verify the clean migration sequence and PostGIS insert, and close the known projection-consistency gap: `Query::dispatch` does not propagate projection errors; create-shop performs a visibility check, but branch mutation commands currently return after event execution without an equivalent projection confirmation. Also address create-shop idempotency: `ShopApp::create_shop` commits the new event stream, then checks the relational projection. If projection dispatch failed, the API can return an error after the shop event is already committed; a client retry currently generates a fresh `shop_id` and may create a duplicate shop. Use an explicit idempotency strategy or query/recover the already-created aggregate before allowing retry. Branch mutation responses also need to match the committed projection state. Keep this slice focused; do not redesign all CQRS infrastructure.

Once that foundation is verified, proceed to **B2.2 — Membership and shop authorization lifecycle.**

Implement the domain/DB/service/API for:
- barber join requests and owner/manager approval/rejection;
- shop invitations and barber acceptance/decline;
- one active membership per user/shop, preserving terminated/rejected/withdrawn history;
- manager invitation/acceptance and owner-only revocation, separate from barber branch assignment;
- owner-authorized membership termination and voluntary departure;
- accepted two-party ownership transfer;
- audit and approved notification boundaries.

Do not implement barber-to-branch assignment approval until membership lifecycle and resource authorization are sound. Do not start B3 services, B4 schedules, or B5 booking.

## Existing source-audit facts

- `barber_profiles` is the canonical public profile keyed by `barber_id`; nullable unique `user_id` represents account ownership. `business_name` is not a shop entity.
- `locations` stores PostGIS `GEOGRAPHY(POINT, 4326)` with a GiST spatial index.
- `barber_location_assignments` is the old direct barber-to-location relation; the existing discovery query uses it. Replace/evolve this path deliberately in B2 without duplicating physical coordinates.
- `AuthContext` provides `user_id` and `active_workspace`; `require_auth` does not authorize shop membership/roles. Shop resource authorization must be explicit and server-side.
- The old `user_shop_memberships` scaffold in the initial auth migration is not the B2 model. It has a legacy `tenant_id`/role/`is_active` shape; it has not been reused or removed. Confirm whether any runtime code still references it before retiring it in a later migration.
- Nominatim is already used for authenticated reverse lookup and text search. Its current development extract is Algeria-only because of local capacity, not product scope. Keep the B2 model worldwide and country-neutral; re-import a suitable extract if needed to inspect OSM object references and boundary geometry.
- MapLibre GL JS and the Stadia initial hosted vector tile target, provider replaceability, native z0–14 source level, provisional camera overzoom, local cache and credit constraints are recorded in [ADR-0001](decisions/ADR-0001-maplibre-and-credit-aware-vector-tiles.md).
- The current shop event/projection technical direction, the `GenericQuery` versus custom `Query` choice, and the open recovery limitation are recorded in [ADR-0002](decisions/ADR-0002-shop-aggregate-and-postgis-projections.md).

## B2 product decisions confirmed

- A shop is a shared business identity independent of a barber profile. The architecture can support a non-barber business owner; initial shop creation is exposed to accounts with an owned barber profile.
- A shop has exactly one owner. Only the owner can appoint a manager by inviting an existing active shop member; the invitee must accept before manager permissions activate. Only the owner can revoke manager permissions immediately; revocation preserves the underlying shop membership and any barber branch assignments. Managers cannot appoint/revoke other managers or transfer ownership. Management authority remains separate from barber-to-branch assignments.
- A barber with active shop membership may request assignment to an active branch. Every request requires explicit approval/rejection by the owner or an authorized manager; pending/rejected requests do not make the barber discoverable. The barber may withdraw a pending request but cannot self-approve.
- The owner or an authorized manager can remove an active barber-to-branch assignment immediately, without a notice/grace period. This does not end shop membership or remove assignments at other branches. The removal is auditable, and branch discoverability is recalculated immediately.
- The owner or an authorized manager can immediately terminate a barber member's entire membership in that shop. The same workflow applies regardless of whether the owner or a manager performs the removal. All of the barber's assignments in that shop are deactivated; other shop memberships, profile, and mobile coverage are unaffected. Managers cannot remove the owner or another manager; ownership changes only through accepted transfer. Membership termination is retained as an auditable state transition; the affected barber and shop owner/authorized managers (excluding the actor from redundant notifications) are notified.
- A barber whose shop membership was terminated may rejoin only through the normal membership workflow (barber request plus owner/manager approval, or shop invitation plus barber acceptance). Rejoining creates a new membership record; the previous membership and assignment history remain preserved and are not reactivated or overwritten.
- A barber may voluntarily leave a shop at any time; the sole owner must transfer ownership first. Voluntary departure immediately terminates that membership and deactivates its branch assignments, preserves history, and sends a confirmation notification to the departing barber plus notifications to the owner/managers. The confirmation identifies the shop and confirms membership/assignment termination. Other shop memberships, barber profile, and mobile coverage remain unaffected.
- Reservation/client notifications are independent from shop-membership notifications. At B5, any reservations affected by a barber's departure or branch-assignment loss must follow the reservation lifecycle and notify their clients separately. Leaving a shop must not silently cancel or mutate reservations; B2 does not implement this booking behavior.
- Both join paths exist: barber join requests require owner/manager approval; shop invitations require barber acceptance.
- Ownership transfer is a two-party proposal to an existing active member. The proposed owner must accept; the previous owner becomes a manager or barber member selected in the proposal. The change is atomic.
- Shop name is required but not globally unique. Initial profile description, logo, cover image, and contact information are optional.
- Every branch has a stable ID, a required display name unique within its shop, and one confirmed physical PostGIS location. Owner/manager must explicitly confirm the adjusted map pin; GPS and reverse-geocoding are suggestions only.
- A branch is publicly discoverable only while it has an eligible barber: active shop membership, explicitly approved and active branch assignment, and listed public barber profile. Pending/rejected assignment requests do not count. An unstaffed branch remains stored but hidden.
- A shop starts private and becomes discoverable with a confirmed first branch and at least one eligible barber. Shop-level owner pause and closure override branch eligibility; an eligible barber's return restores discovery automatically unless visibility is paused or the shop is closed.
- Shop closure preserves records and disables new join requests/invitations and branch assignments. Reopening does not bypass visibility or eligibility requirements.
- Multi-branch support is included structurally, with no fixed database branch cap. Future paid-plan limits are server-side entitlements; downgrade must not delete branches. Pricing and exact limits are deferred.
- Branch hard deletion is unavailable to shop owners/managers. Only an explicitly accepted deletion request from authorized Barberaus Support may authorize deletion, even where history exists. The workflow must preserve an audit trail and handle historical references under the applicable retention policy; this product rule is not itself a legal-compliance guarantee.
- Ordinary branch deactivation is reversible and does not require Support: the shop owner can deactivate a branch, which hides it from discovery and prevents new barber assignments while preserving all existing records and assignments. Reactivation restores it only when normal shop/branch eligibility rules are met.
- An account cannot be deleted while it owns a shop. For an active shop, the owner must first complete an accepted ownership transfer. A closed shop requires a controlled Support-assisted ownership-transfer or closure/retention resolution before account deletion, so the business is not orphaned; the exact Support workflow and retained-record handling remain to be defined.
- Account deletion for a non-owner account terminates all active memberships in shops where the account is a manager or ordinary barber member, and deactivates all branch assignments under those memberships. Preserve membership, assignment, and audit history; notify each affected shop's remaining owner and authorized managers, excluding the deleted account from redundant notifications. Apply the account-deletion/retention policy to personal-data references.
- The same account-deletion workflow cancels every pending shop invitation, join request, manager invitation, and barber-to-branch assignment request where the deleted account is the requester, invitee, or intended assignee. Do not auto-accept or transfer pending items. Preserve cancellation/audit history and notify the other affected participants. Completed or otherwise finalised items remain unchanged.
- Retained shop membership, branch-assignment, and audit history remains visible to that shop's owner and authorized managers. Replace the deleted account's personal identity with the neutral label “Deleted account” wherever it appears in those shop-history views.

## B2 decisions still to resolve

- Finalize the country-neutral mobile-coverage identity and geometry contract using Nominatim/OSM object references and canonical application PostGIS geometry. Verify the current development extract or re-import a suitable one if needed; production Nominatim data and capacity must support the intended worldwide service footprint.
- Determine the schema-level replacement/retirement of `barber_location_assignments` as it becomes shop-owned branch assignments. Existing development rows and manually provisioned development records do not need a data backfill because the database is disposable.
- How discovery combines shop-branch and mobile-coverage paths without duplicating barber results.
- **Deferred beyond B2:** Support-approved branch hard deletion and Support-assisted resolution of closed-shop ownership before account deletion. Both require the future Backoffice management system. Until it exists, branch hard deletion is unavailable and account deletion remains blocked while the account owns a closed shop.
- Verify the Nominatim/OSM object identity and polygon geometry available for the needed administrative areas in the current development extract; re-import a suitable extract if necessary. Confirm the intended production Nominatim data/deployment and update strategy can support worldwide coverage.
- Select the production OSM-derived tile provider/deployment and verify its terms, attribution, caching, and capacity.

Keep this milestone limited to B2. Do not design B3 services, B4 schedules, or B5 booking as part of this task.

## Explicit exclusions from B2

- Service catalogue or barber-owned service CRUD (B3).
- Working schedules, exceptions, and availability slots (B4).
- Booking/reservation endpoints, confirmation state machines, and booking UX (B5).
- Payments, cancellations, reviews, business analytics, and community feed/sharing (Later).

## Working rules

- Inspect source, migrations, routes, and tests before modifying them.
- Keep confirmed requirements distinct from proposals and unresolved choices.
- Reuse PostGIS `locations`; do not add a duplicate geospatial system.
- Keep `account_views` limited to account/client projection data.
- Report implementation and verification separately.
- No GitHub Actions workflows/minute consumption unless requested.
- No PR merge without explicit product-owner approval.
