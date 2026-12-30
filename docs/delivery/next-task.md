# Delivery Handoff — B2 Backend Finalization

**Snapshot date:** 2026-12-30  
**Repository:** `ELHouGC/barberaus`  
**Implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop foundation, membership and lifecycle workflows](https://github.com/ELHouGC/barberaus/pull/25), open and unmerged  
**Latest user-verified code commit:** `5503f03bce668bd0e3cacd7bcfa5e702b4ad7247`; current implementation head also contains the first ADR-0008 workspace/tenant-authorization increment and is awaiting local verification.  
**Latest user-reported notification verification:** at `583d6e52568bfd89a05c4c83b3d8eafc34dcd18b`, `cargo fmt --all` and `cargo test --no-run` completed; full `cargo test` reported **182 passed, 0 failed, 6 ignored**; the live Redis reconnect test reported **1 passed**. This predates account deletion and is not verification of the current head.  
**Latest implementation:** resumable non-owner account deletion, guarded authentication/session creation, Shop-aggregate relationship cleanup, recovery worker and anonymization are implemented and locally verified. At `5503f03`, the user reports **182 passed, 0 failed, 10 ignored** in the full suite and **4 passed, 0 failed** across the four ignored account-deletion E2Es.  
**Current milestone:** B2 — Shops, memberships, branches and local mobile service areas.

**Remaining B2 backend sequence:**
1. **Complete.** Account deletion was locally verified by the user at `5503f03`: full suite **182 passed, 0 failed, 10 ignored**; account-deletion E2Es **4 passed, 0 failed**.
2. Locally verify the new ADR-0008 increment: `cargo fmt --all -- --check`, `cargo test barber_workspace_context -- --nocapture`, `cargo test --no-run`, the full `cargo test` suite, and `cargo test shop_authorization_is_scoped_to_each_membership_and_aggregate -- --ignored --nocapture` against a dedicated PostgreSQL/PostGIS `TEST_DATABASE_URL`.
3. Complete the endpoint/read/write tenant-isolation audit and add any missing adversarial cases under [ADR-0008](decisions/ADR-0008-shop-tenant-context-and-switching.md), then accept the ADR and B2 backend contract.
4. Prove authenticated streaming-fetch, cancellation, reconnect and REST catch-up on Android and iOS before enabling SSE in native clients. Device registration and FCM/APNs remain separate future delivery work.

After B2 backend acceptance, integrate selected-shop switching and the remaining B2 frontend workflows. Start B3 only after that frontend pass.

## ADR-0008 implementation increment (local verification pending)

Implemented on the branch:
- Added `BarberAuthContext`, an authenticated extractor that requires the JWT's `BARBER` workspace claim.
- Replaced the authenticated context in all 40 shop handlers; the router continues to apply `require_auth`.
- Added three unit tests for BARBER acceptance, CLIENT rejection and missing auth claims.
- Added ignored PostgreSQL/PostGIS E2E coverage for cross-shop role isolation, foreign resource IDs, read-model scoping, manager revocation and per-shop branch assignments. Run it with `TEST_DATABASE_URL`:
  `cargo test shop_authorization_is_scoped_to_each_membership_and_aggregate -- --ignored --nocapture`.

This is the workspace boundary, not the final tenant authorization audit. A selected `shop_id` remains an untrusted route input and every operation must independently validate current persisted shop permissions. No `active_shop_id` token claim or shop-switch endpoint was added. See [ADR-0008](decisions/ADR-0008-shop-tenant-context-and-switching.md).

## Current state

### B2.1 — Shop and first-branch foundation

Implemented on the feature branch:

- `shops`, `shop_memberships`, `shop_branches` and `shop_audit_events`.
- A per-shop `ShopAggregate` event stream for private draft creation, initial confirmed branch, branch addition, reversible deactivation and reactivation.
- Atomic normalized projections into shop, owner-membership, branch, audit and existing PostGIS `locations` records.
- Authenticated list/create/add/deactivate/reactivate endpoints. Initial shop creation requires an owned barber profile.
- Shop creation uses an owner-scoped UUID `Idempotency-Key`; stable derived IDs make a same-intent retry return the original shop and branch.
- Event/projection head checks and ordered, idempotent replay repair incomplete projections on access. Branch commands verify projection currency before and after execution.

**User verification at code HEAD `8fbae02`:**
- Regular `cargo test`: 107 passed, 0 failed, 1 ignored.
- Dedicated PostgreSQL/PostGIS projection-recovery E2E: 1 passed, 0 failed.
- The E2E covers the ShopApp create/add/deactivate/reactivate path, a failed projection transaction, retry-based repair, stable IDs, no duplicate event/rows, and idempotency-key payload conflict.

Projection recovery is retry-on-access, not a background worker or durable retry queue. The CQRS query interface still does not propagate projection errors directly to command callers; an event can remain committed while its relational projection is unavailable until a retry succeeds. This limitation is documented in ADR-0002.

### B2.2 — Membership lifecycle and shop authorization

**The B2.2 schema and first membership-request workflow are implemented and locally verified at `24ed7cd357d4b0e4f50010176ce145d9775e75ac`.**

- Migrations: `server/migrations/20261219100000_b2_membership_lifecycle.sql` and `server/migrations/20261220120000_b2_shop_invitation_inbox_index.sql` (user-leading partial index for pending inbox reads).
- ADR: [ADR-0003 — Shop membership, manager authority and ownership transfer](decisions/ADR-0003-shop-membership-and-ownership-lifecycle.md).
- Barber identity and profile lifecycle correction: [ADR-0004 — Barber profile ownership and event-sourced lifecycle](decisions/ADR-0004-barber-profile-event-sourced-lifecycle.md).
- Existing `shop_memberships` now admits an explicit `cancelled` terminal state and constrains pending states to their matching join origin.
- `shop_manager_grants` represents manager invitation/acceptance/revocation separately from barber membership and branch assignment.
- `shop_ownership_transfers` stores a two-party transfer proposal against two existing membership records.
- `server/build.rs` now watches the migrations directory and existing SQL files. SQLx `migrate!()` embeds migrations at compile time; without a Cargo build-script watcher, adding a migration may not cause the embedded migrator to be rebuilt.

The first PostgreSQL E2E run returned `VersionMissing(20261219100000)` because SQLx's compile-time embedded migrator was stale. `server/build.rs` now watches the migration directory and SQL files; after rebuilding, the user reran the full suite and E2E successfully. Do not delete migration history rows or reset the database to work around future stale-binary symptoms.

**Verified on 2026-12-19 at `24ed7cd357d4b0e4f50010176ce145d9775e75ac`:** the complete migration sequence, including this migration, applied successfully. The full `cargo test` suite reported **111 passed, 0 failed, 1 ignored**; the dedicated PostgreSQL/PostGIS E2E reported **1 passed, 0 failed**.

### First workflow slice implemented and locally verified

- Added `ShopMembershipSnapshot` state and CQRS commands/events for barber join-request submission, owner approval/rejection and applicant withdrawal.
- Added transactional projection updates into `shop_memberships` and `shop_audit_events`.
- Added application-level barber-profile ownership validation and projection-current checks around mutations.
- Added owner/active-manager-filtered pending-request listing and authenticated routes:
  - `POST /api/v1/shops/{shop_id}/join-requests`
  - `GET /api/v1/me/shops/{shop_id}/join-requests`
  - `POST /api/v1/me/shops/{shop_id}/join-requests/{membership_id}/approve`
  - `POST /api/v1/me/shops/{shop_id}/join-requests/{membership_id}/reject`
  - `POST /api/v1/shops/{shop_id}/join-requests/{membership_id}/withdraw`
- Domain tests cover pending/active states, duplicate active/pending requests, owner-only review before manager grants, active-manager review, applicant-only withdrawal, terminal-history retention and rejoining with a new membership ID.
- The PostgreSQL/PostGIS E2E now covers approval, rejection, withdrawal, pending-list owner filtering, duplicate pending rejection and non-barber account rejection. The user ran the full suite and dedicated PostgreSQL/PostGIS E2E on the branch head stated above; the join-request paths passed.

**Remaining B2 backend scope:** the owner-scoped mobile-area API and unified shop/mobile discovery are implemented and locally verified. The durable notification inbox/outbox and authenticated inbox HTTP endpoints are now implemented; verify the latest HTTP API increment, then complete outbox delivery transports, non-owner account deletion, and ADR-0008 selected-shop tenant-context/cross-tenant authorization before backend acceptance. The product behavior and implemented query contract are recorded in ADR-0007. The first preparatory code slice exposes optional OSM object identity and feature metadata in location-search suggestions. The user locally verified the focused mapping test and full Cargo suite at `44b9a66`: **133 passed, 0 failed, 2 ignored**; `npm run build` also passed. The selected-boundary resolver is locally verified: it resolves selected OSM ways/relations through Nominatim, requires exact OSM identity and an administrative boundary Polygon/MultiPolygon, and exposes the resolved metadata/GeoJSON through the application service. The shared-area persistence slice adds migration `20261221150000_b2_geographic_areas.sql`, deterministic OSM-identity area IDs, a PostGIS-backed `geographic_areas` upsert with topology/dimension/WGS84 validation, and the separate `barber_mobile_service_areas` relation. The five focused service unit tests passed. The user then reported the complete `cargo test` suite at branch HEAD `267df8913ad1f27a42ff0e2d00976c9ecc79529e`: **143 passed, 0 failed, 3 ignored** (146 tests total), and the dedicated PostgreSQL/PostGIS catalogue/relation E2E: **1 passed, 0 failed**. This verifies the migration, geometry normalization and rejection, stable OSM identity/upsert behavior, and the barber-area FK/uniqueness relation. The earlier `ST_NDims` test decoder mismatch (`INT2` vs Rust `i32`) was corrected to `i16` in `6fe11e86e6c9613163068a8fbe727583c21d7626`. The catalogue and relation are locally verified. The BarberProfile-owned selection slice is now implemented and user-verified: `SetMobileServiceAreas` appends `MobileServiceAreasSet`, canonicalizes the selected UUID set, rejects duplicate/nil IDs, treats an unchanged set as a no-op, and uses an empty set to disable mobile service. The custom PostgreSQL projection updates the profile timestamp, replaces `barber_mobile_service_areas`, and appends the audit event transactionally. The user reported the focused `cargo test mobile_service -- --nocapture` run: **11 passed, 0 failed**; the extended ignored BarberProfile/PostgreSQL E2E: **1 passed, 0 failed**; and full `cargo test`: **147 passed, 0 failed, 3 ignored** (150 total), on code HEAD `46a8a3536b486e3238b82d1215d2fa2379ec9171`. `cargo fmt --check` initially identified three formatting-only diffs: the command enum and trailing blank line in `aggregate.rs`, plus the import layout in `barber_profile_projection_e2e.rs`. Those exact rustfmt changes are committed in `6b906fa1` and `9dc45731`; the user subsequently reran `cargo fmt --check` and confirmed it was clean on the current verification branch. The `AccessError::TenantContextRequired` and `MembershipNotFound` dead-code warning remains non-fatal. The owner-scoped mobile-area API is implemented and locally verified. It exposes authenticated `GET` and `PUT /api/v1/me/barber-profile/mobile-service-areas`; PUT accepts selected OSM way/relation identities only, resolves and validates polygons server-side through Nominatim/PostGIS, replaces the complete selection, and accepts an empty array to clear mobile service. The owner-scoped PostgreSQL query returns only the authenticated account's profile selection. DTO validation now returns a field violation when a selected OSM object has no supported administrative boundary, and unauthenticated-route tests cover GET/PUT. The ignored PostgreSQL E2E now covers list/replace/clear, shared boundaries across two barbers, overlapping polygons, point-in-polygon coverage, idempotency, profile isolation, and a failed MobileServiceAreasSet projection followed by replay-on-read recovery. The user subsequently confirmed `cargo fmt --check`, `cargo test --no-run`, the dedicated BarberProfile/PostgreSQL E2E (**1 passed**) and the full suite (**153 passed, 0 failed, 4 ignored**). Unified shop/mobile discovery is implemented and its dedicated PostgreSQL/PostGIS E2E passed (**1 passed, 0 failed**) when run separately from the default suite. The agreed delivery sequence remains: finish the B2 backend first, then perform the frontend integration pass, then begin B3.

## Execution status

**Verified implementation slice: BarberProfileAggregate and owned-profile lifecycle correction.** Implemented on `feat/b2-shop-domain-foundation`. The user reported `cargo test`: **122 passed, 0 failed, 1 ignored**, plus the BarberProfile projection E2E **1 passed** and the Shop/PostGIS E2E **1 passed**. This replaces direct SQL onboarding with an event-sourced create command, a transactional `barber_profiles` and audit projection, ordered replay-on-access recovery, and mandatory account ownership. ShopApp uses the shared BarberProfileApp to resolve barber identities. Shop memberships, invitations, manager grants, branches, ownership transfers and barber-to-branch assignments remain ShopAggregate responsibilities. See ADR-0004 and ADR-0006. This does not add a BarberProfile recovery worker; repair remains synchronous replay-on-access.

**Previous completed backend slice: membership termination, roster and two-party ownership transfer.** Implemented on `feat/b2-shop-domain-foundation` and locally verified at HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011`. The transfer lifecycle includes owner-only proposals to an existing active barber membership, recipient-only inbox/accept/reject, owner withdrawal, atomic acceptance projection updating both membership roles and both shop owner pointers, and manager-grant cleanup. A pending transfer targeting a member is cancelled atomically if that member leaves or is terminated; the E2E verifies both exit paths and that the owner can create a fresh proposal afterward.

### Verified: shop publication, visibility and reversible closure

The user ran the full suite: **127 passed, 0 failed, 2 ignored**. The dedicated Shop/PostgreSQL/PostGIS lifecycle E2E reported **1 passed, 0 failed**. These results verify publication while private, owner visibility changes, closure, restoration of the prior lifecycle state, closed-shop join/invitation guards and the audit sequence.

### Verified local verification — barber-to-branch assignment slice

The user reported the full `cargo test` suite at parent commit `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`: **132 passed, 0 failed, 2 ignored**. The dedicated Shop/PostgreSQL/PostGIS lifecycle E2E initially exposed a stale audit-count expectation: assignment membership termination adds one retained termination event. The test expectation and affected event indexes were corrected in commit `72b0251a57ce4670816737b632e1da03950106c7`; after pulling that commit, the user reran the dedicated E2E and reported **1 passed, 0 failed** (84.57 seconds). No database reset was required; the migration applied through the configured test database. The full suite was run before this test-only expectation correction; the targeted E2E was rerun on the corrected branch HEAD. The earlier BarberProfile projection E2E does not need rerunning for this shop-only change.

### Barber-to-branch assignment lifecycle — implemented and locally verified

- The assignment lifecycle is recorded in [ADR-0006 — Barber-to-branch assignments](decisions/ADR-0006-barber-to-branch-assignments.md).
- Active shop members with an account-owned BarberProfile can request assignment to an active branch. Each member may have multiple branch assignments, but only one pending/active assignment per branch.
- The owner or an active manager can approve or reject. The member can withdraw a pending request or end their own active assignment. The owner or an active manager can end an ordinary barber's active assignment; managers cannot end the owner's or another manager's assignment.
- Membership termination or voluntary leave cancels pending assignment requests and ends active assignments in the same ShopMembershipTerminated event/projection transaction.
- Branch deactivation cancels pending assignment requests. Existing active assignments remain retained as active but are not eligible for discovery while their branch is deactivated; reactivation restores the branch without creating new assignment records.
- A closed shop blocks new assignment requests and approvals. Pending assignments may still be rejected or withdrawn, and active assignments may still be ended.
- New migration: `server/migrations/20261221130000_b2_branch_assignments.sql`. It adds retained lifecycle rows, composite shop/membership and shop/branch foreign keys, a partial unique index for current assignments and membership/branch history indexes.
- Manager/owner assignment history and member-owned assignment history are exposed through authenticated read endpoints. The assignment remains a ShopAggregate concern and is not duplicated into BarberProfileAggregate.

### Shop publication and closure workflow — implemented and locally verified

- Decision recorded in [ADR-0005 — Shop publication, visibility and reversible closure](decisions/ADR-0005-shop-publication-visibility-and-closure.md).
- `POST /api/v1/me/shops/{shop_id}/publish` — owner publishes a draft shop.
- `POST /api/v1/me/shops/{shop_id}/visibility` — body: `{ "enabled": true|false }`; owner changes the public visibility preference independently from publication status.
- `POST /api/v1/me/shops/{shop_id}/close` and `POST /api/v1/me/shops/{shop_id}/reopen` — owner closes or reopens; reopening restores the previous draft/published state.
- `GET /api/v1/me/shops` now includes `public_visibility_enabled` in each summary.
- Lifecycle changes are persisted as ShopAggregate events and projected into `shops` plus `shop_audit_events` atomically. The existing schema already contains `status`, `public_visibility_enabled` and `closed_at`; no migration was added.
- Actual public discovery filtering is not implemented in this slice. It will be enforced with active branch assignments and the unified discovery query.

### Shop invitation workflow

- Shop owner can invite an existing account-owned barber profile by its public `barber_id`. The server resolves the profile to its account and does not accept a client-supplied `user_id`.
- Invitation creates a retained `shop_invitation` membership row in `pending_acceptance`, with the owner recorded as `created_by_user_id`.
- Only the invited account can accept or decline. Acceptance changes the membership to `active`; decline is retained as `rejected` with terminal timestamps.
- Added an authenticated pending-invitation inbox. It lists only pending invitations addressed to the current account, including the shop name and invitation timestamp; accepted/declined invitations disappear from the inbox.
- A declined invitation can be reissued with a new membership ID; prior membership history remains.
- Join requests and shop invitations share the active/pending membership uniqueness constraints.
- Aggregate commands/events, transactional PostgreSQL/audit projections, HTTP DTOs/handlers/routes and error mappings are added.
- Shop/barber invitations remain owner-only. The new manager appointment is a separate permission grant, not a barber membership or a shop invitation.

### Membership termination and roster API — implemented and locally verified at `ff0e8da`



- `GET /api/v1/me/shops/{shop_id}/members` — active roster for the owner or an active manager, including membership ID, barber identity, role and effective manager status.
- `POST /api/v1/me/shops/{shop_id}/memberships/{membership_id}/terminate` — owner or active manager terminates a barber membership; manager cannot terminate the owner or another manager.
- `POST /api/v1/me/shops/{shop_id}/leave` — active barber member leaves; owner must transfer ownership first.
- Membership history is retained. Pending manager grants are cancelled, active grants revoked, and any pending ownership transfer targeting that member is cancelled in the same event/projection transaction as membership termination.

### Ownership transfer API — implemented and locally verified at `ff0e8da`

- `POST /api/v1/me/shops/{shop_id}/ownership-transfers` — owner proposes a transfer to an existing active member; body includes `proposed_owner_membership_id` and `previous_owner_role` (`barber` or `manager`).
- `GET /api/v1/me/ownership-transfers` — proposed owner's pending transfer inbox.
- `POST /api/v1/me/shops/{shop_id}/ownership-transfers/{transfer_id}/accept` or `/reject` — only the proposed owner.
- `POST /api/v1/me/shops/{shop_id}/ownership-transfers/{transfer_id}/withdraw` — only the current owner.
- Acceptance updates the owner pointer and both existing membership roles in the same shop projection transaction. The former owner's selected manager permission is created atomically when requested.

### API added

- `GET /api/v1/me/shop-invitations` — current account's pending invitations.
- `POST /api/v1/me/shops/{shop_id}/invitations` — JSON body: `{ "barber_id": "..." }`.
- `POST /api/v1/me/shops/{shop_id}/invitations/{membership_id}/accept`.
- `POST /api/v1/me/shops/{shop_id}/invitations/{membership_id}/decline`.


### Previous slice — manager-grant lifecycle implemented and locally verified

- The owner can appoint an existing active barber member by inviting the member's public `barber_id`. The server resolves the account through the canonical barber profile and then checks for active membership in that shop.
- Only the invited account may accept or decline. The owner may cancel a pending manager invitation or revoke an accepted manager grant. Declined, cancelled and revoked rows are retained; re-inviting creates a new grant ID.
- Manager permission is separate from `shop_memberships.member_role`. A manager remains a barber member, and the shop summary exposes the effective `is_manager` capability.
- Authorization requires both an active manager grant and its linked active barber membership.
- Active managers may list and approve/reject barber join requests. They cannot issue barber invitations, appoint/revoke managers, manage branches or transfer ownership. Those operations remain owner-only or deferred.
- Added a manager invitation inbox, owner-scoped current grant list, aggregate commands/events, transactional PostgreSQL/audit projections, repository queries, HTTP DTOs/handlers/routes and public error mappings.
- Added aggregate tests and extended the PostgreSQL/PostGIS E2E for manager account resolution, inbox scope, acceptance/decline/cancel/revoke, owner-only controls, manager review, effective manager flags and immediate permission loss after revocation.
- The user verified the complete branch after the test-cleanup and formatting changes: `cargo test` reported **119 passed, 0 failed, 1 ignored**; the dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records` reported **1 passed, 0 failed**.

### Manager-grant API added

- `GET /api/v1/me/shop-manager-invitations`
- `POST /api/v1/me/shops/{shop_id}/manager-invitations` — body: `{ "barber_id": "..." }`
- `POST /api/v1/me/shops/{shop_id}/manager-invitations/{manager_grant_id}/accept`
- `POST /api/v1/me/shops/{shop_id}/manager-invitations/{manager_grant_id}/decline`
- `POST /api/v1/me/shops/{shop_id}/manager-invitations/{manager_grant_id}/cancel` — owner only
- `GET /api/v1/me/shops/{shop_id}/manager-grants` — owner only
- `POST /api/v1/me/shops/{shop_id}/manager-grants/{manager_grant_id}/revoke` — owner only

### Tests locally verified at HEAD `7bee38ff1add131c0627f49f0c185d12f82b4112`

- Domain tests cover pending → active acceptance, owner-only invitation, invitee-only response, decline retention, repeated-response rejection, re-invitation with a new ID, duplicate active/pending prevention and cross-path uniqueness with barber join requests.
- The dedicated PostgreSQL/PostGIS E2E covers profile resolution, unknown barber IDs, authorization, invitation persistence, recipient-only inbox visibility, inbox removal after acceptance, decline, re-invitation, lifecycle timestamps and audit projection events.

### Previous verification — barber invitations

At code HEAD `7bee38ff1add131c0627f49f0c185d12f82b4112`:
- `cargo fmt` was applied and the formatting changes were committed and pushed.
- Full `cargo test`: **115 passed, 0 failed, 1 ignored**.
- Dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records`: **1 passed, 0 failed**.
- The test run emitted two compiler warnings; their review is deferred as requested.

### Manager-grant verification — complete

At branch HEAD `f733cd63c9aa8ca3bc4cfd20f966df8257aff313`, the user confirmed:
- `cargo test`: **119 passed, 0 failed, 1 ignored**.
- Dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records`: **1 passed, 0 failed**.
- A formatting-only commit, `(style): apply code formating`, was pushed after restoring the stashed formatting changes.

Membership termination/leave/roster, ownership transfer, shop publication/visibility/closure, branch assignments, mobile-service areas and unified shop/mobile discovery are implemented on PR #25. The latest reported default Cargo suite is **153 passed, 0 failed, 4 ignored**; the separately invoked unified discovery PostgreSQL/PostGIS E2E is **1 passed, 0 failed**. Remaining B2 backend work is ADR-0008 selected-shop tenant-context and cross-tenant authorization finalization; native Android/iOS SSE proof remains a separate release gate. Frontend integration starts only after B2 backend acceptance; B3 follows that pass, with B4 and B5 later.

## Source and architecture facts

- `BarberProfileAggregate` is the source of truth for an account-owned barber profile, keyed by its separate, deterministic `barber_id`. `barber_profiles.user_id` is NOT NULL and UNIQUE; accountless/manual directory profiles are no longer supported. `barber_profiles` is the normalized read projection. `business_name` is not a shop entity.
- `locations` stores PostGIS `GEOGRAPHY(POINT, 4326)` with a GiST spatial index. Reuse it; do not create a duplicate geospatial store.
- `barber_location_assignments` is the legacy direct barber-to-location relation used by existing discovery. Shop-owned branch assignments are now implemented separately in `shop_branch_assignments`; audit the legacy relation during local mobile-service-area and unified-discovery design, and decide its replacement/retirement deliberately without assuming a production backfill.
- `AuthContext` provides `user_id` and `active_workspace`; `require_auth` authenticates but does not authorize shop membership or roles.
- The legacy `user_shop_memberships` in the initial auth migration has a `tenant_id/role/is_active` scaffold. It is not the B2 model and should not be reused. No runtime reference was found in the B2.1 source audit; leave it untouched until a dedicated retirement migration.
- One `BarberProfileAggregate` event stream exists per barber profile and projects the canonical profile row plus a queryable audit timeline transactionally. ShopApp uses the shared BarberProfileApp to resolve account ownership and public `barber_id` values.
- One `ShopAggregate` event stream exists per shop. It owns shop identity and publication/visibility/closure state, branches, memberships, shop/manager invitations, manager grants, ownership transfers and barber-to-branch assignments. Do not duplicate these shop-scoped relationship events in BarberProfileAggregate. Its custom `cqrs_es::Query<ShopAggregate>` updates normalized relational rows and PostGIS atomically. `GenericQuery` remains suitable for the simple JSONB `AccountView`.
- Nominatim is already used for reverse lookup and text search. The current Algeria-only extract is a local development data constraint, not product scope. Barberaus itself must support users and location workflows across countries; do not hardcode Algeria-only behavior. This global product reach is separate from a barber's local mobile-service area: an individual barber is only discoverable for the places they actually serve.
- MapLibre GL JS and the initial Stadia vector-tile target, provider replaceability, source zoom, cache and credit constraints are recorded in [ADR-0001](decisions/ADR-0001-maplibre-and-credit-aware-vector-tiles.md).

## Product rules confirmed for B2

### Shop identity, ownership and branches

- A shop is a shared business identity independent of a barber profile. The architecture can support a non-barber owner; initial shop creation is currently exposed to accounts with an owned barber profile.
- Every shop has exactly one owner. Shop name is required but not globally unique. Description, logo, cover image and contact information are optional.
- Branches have stable IDs, a required display name unique within their shop, and one explicitly confirmed physical PostGIS location. GPS/reverse-geocoding are suggestions; the owner/authorized manager must confirm the adjusted pin.
- A shop starts in `draft`, which is private regardless of its visibility preference. Only the owner may publish, change public visibility, close or reopen the shop. Publication and `public_visibility_enabled` are separate states.
- Closing preserves the shop and its history. It records whether the shop was `draft` or `published`; reopening restores that previous state rather than implicitly publishing a draft. The owner may prepare the visibility preference while the shop is closed.
- A closed shop blocks new join requests and invitations, branch-management changes and acceptance/approval transitions. Existing pending requests/invitations may still be rejected, declined, cancelled or withdrawn; closing does not erase or silently accept them.
- The unified shop/mobile discovery query includes a shop arrangement only when the shop is `published` and publicly visible, the branch is active and confirmed, the barber has active membership and an active branch assignment, and the listed profile is eligible. The same query independently handles selected mobile-area coverage and deduplicates barbers across both paths.
- An eligible barber requires active shop membership, an explicitly approved active assignment to that branch, and a listed public barber profile. Pending/rejected assignment requests do not count. An unstaffed branch remains stored but hidden.
- Shop closure preserves records and disables new join requests/invitations and branch assignments. It also blocks acceptance/approval while closed but leaves decline/rejection/withdrawal paths available to resolve pending work. Reopening restores the prior draft/published state and does not bypass eligibility/visibility.
- Multi-branch support is structurally uncapped. Any future paid-plan limits are server-side entitlements; downgrade must not delete branches.
- Owners/managers cannot hard-delete branches. Only a separately accepted Support deletion request may authorize deletion; this requires future Backoffice. Ordinary owner branch deactivation remains reversible, hides the branch and prevents new assignments, without deleting current records/history.
- A shop owner cannot delete their account. An active shop requires accepted ownership transfer first. Closed-shop ownership resolution remains Support-assisted and deferred until Backoffice exists.

### Membership, manager authority and transfer

- Both joining paths exist: barber request requires owner/manager approval; shop invitation requires barber acceptance.
- One active membership per user/shop. A rejected, withdrawn, cancelled or terminated membership is retained; rejoining creates a new membership ID.
- A shop invitation is not active membership until the barber accepts. A barber request is not active membership until owner/manager approval.
- Only the owner may appoint a manager by inviting an existing active shop member. The invitee must accept. Only the owner can revoke manager permission. Manager status is separate from barber membership and branch assignments; revoking it does not end membership or assignments.
- The owner or an authorized manager can terminate an ordinary barber membership immediately. A manager cannot terminate the owner or another manager. Membership termination ends that member's shop assignments, but does not affect their other shop memberships, barber profile or their own local mobile-service area.
- A barber may leave at any time. The sole owner must transfer ownership first. Leaving terminates membership and shop assignments immediately while preserving history. It does not silently cancel or mutate reservations; B5 reservation lifecycle handles client impacts separately.
- A terminated barber may rejoin only through the normal request or invitation path, creating a new membership record.
- Ownership transfer is a two-party proposal to an existing active member. The proposed owner must accept. The previous owner becomes either a barber member or manager as selected in the proposal. Acceptance is atomic.
- Managers cannot appoint/revoke managers or transfer ownership. Management authority is not a branch assignment.
- Notifications follow committed membership/manager/transfer transitions. Reservation/client notifications are independent and remain outside B2.

### Account deletion and retained history

Implemented and locally verified at `5503f03` (full suite: 182 passed, 0 failed, 10 ignored; account-deletion E2Es: 4 passed, 0 failed; user-reported).

- The authenticated endpoint is `DELETE /api/v1/me/account`. It returns 204 after completion and 409 `ACCOUNT_OWNS_SHOP` when the account still owns a shop; ownership must be transferred first.
- Deletion is resumable. The account is marked pending and deactivated before relationship cleanup; protected routes, refresh and workspace switching are blocked, existing refresh sessions are revoked, and SSE closes when it rechecks account state.
- Active memberships leave through the Shop aggregate, which ends branch assignments and manager grants and cancels pending transfers. Pending join requests are withdrawn; pending shop invitations are declined. Existing Shop projection notifications notify remaining owners/managers, including `shop_member_left` and `shop_join_request_withdrawn`.
- A startup background worker retries pending deletions every 30 seconds so a disconnect or expired initiating token does not strand the account.
- The final transaction retains terminal membership/assignment/shop audit history, neutralizes the BarberProfile, redacts direct identity and client-profile event data, removes the deleted account's private inbox/verification/session records, and queues saved-avatar removal through the existing durable cleanup outbox.
- Shop-owner deletion remains blocked until ownership is transferred. Historical Shop event envelopes retain pseudonymous UUID references; the proposed retention and privacy policy is recorded in [ADR-0010](decisions/ADR-0010-account-deletion-and-retained-history.md) and still requires product-owner review.

## B2 decisions still open or deferred

- The product behavior is defined in the B2 roadmap: optional mobile/home visits within barber-selected towns, communes or local administrative equivalents. Do not substitute a barber travel-radius setting. The technical contract and implementation sequence are in [ADR-0007 — Barber mobile service areas](decisions/ADR-0007-barber-mobile-service-areas.md). Location-search suggestions expose optional OSM identity and feature metadata; the server resolves selected ways/relations through Nominatim and persists validated administrative polygons in the shared PostGIS catalogue. The owner-scoped list/replace API is implemented and locally verified. Verify boundary availability in representative countries; country-neutral app behavior is separate from the local area each barber serves.
- The unified discovery query no longer reads `barber_location_assignments`; the legacy table remains in the schema pending a separate deliberate retirement decision. Development data is disposable; no production backfill may be assumed.
- The unified query now combines shop-branch radius eligibility and mobile polygon coverage, returns one barber with all matching arrangements, and leaves mobile-only branch distance null. The legacy `barber_location_assignments` table is retained but no longer used by this discovery query.
- Select production OSM-derived tiles and verify provider terms, attribution, caching and capacity.
- Branch hard deletion and Support-assisted closed-shop ownership resolution require the future Backoffice and remain outside the current implementation.

## Notification delivery — implementation status (2026-12-30)

ADR-0009 is accepted. The B2 branch now includes:
- PostgreSQL durable inbox and per-channel transactional outbox migration.
- Repository operations for caller-transaction inserts, idempotency, workspace-scoped inbox reads, unread counts, mark-read and lease-protected outbox records.
- Shop projection notification creation for membership, manager, ownership-transfer and branch-assignment event families, with inbox/outbox writes in the same transaction as the shop projection and audit event.
- Authenticated inbox endpoints: `GET /api/v1/me/notifications`, `GET /api/v1/me/notifications/unread-count`, and `POST /api/v1/me/notifications/{notification_id}/read`. User and CLIENT/BARBER scope come from the authenticated session; cross-workspace IDs are non-disclosing.

The latest inbox HTTP API increment still needs local verification. Earlier notification-repository PostgreSQL E2E verification predates this API increment and is not a substitute for verifying it.

Implemented on PR #25: dedicated realtime outbox worker, Redis Pub/Sub publisher/subscriber, recipient/workspace-scoped local fan-out, authenticated SSE and live Redis reconnect/resync. The notification increment was locally verified at `583d6e5` (182 tests passed; live Redis reconnect 1 passed), but those results predate account deletion. Join-request withdrawal now also notifies the shop owner and active managers. Still outstanding: prove Android/iOS streaming-fetch; implement device registration and FCM/APNs delivery. The standalone legacy WebSocket client is not the active notification transport and has no matching server route.

## Explicit exclusions

- B3: service catalogue / barber-owned service CRUD.
- B4: working schedules, exceptions and availability slots.
- B5: reservation/booking lifecycle and UX.
- Later: payments, cancellations, reviews, analytics, Backoffice, community sharing.

## Working rules

- Inspect source, migrations, routes and tests before modifying them.
- Keep confirmed requirements distinct from proposals and unresolved choices.
- Report implementation and verification separately.
- Follow the product owner's local-first verification preference. Do not add GitHub Actions workflows unless explicitly requested. Keep device verification local and report exact tested commits.
- Keep PR #25 open and unmerged pending B2 backend acceptance and explicit product-owner approval. No PR is merged without explicit approval.
