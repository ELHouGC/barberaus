# ADR-0003 — Shop membership, manager authority and ownership transfer

- Status: Accepted
- Date: 2026-12-19
- Decision owners: Product owner / engineering

## Context

B2.1 introduced a shop aggregate, an initial owner membership, branches and normalized projections. B2.2 must support more than one barber per shop while retaining membership history and enforcing server-side authority. A manager is a shop permission, not a different kind of barber profile or branch assignment. Ownership transfer must not create a second shop or silently replace membership history.

The confirmed product rules require two ways to join a shop (barber request and shop invitation), accepted manager appointment, owner-only manager revocation, immediate membership termination or voluntary departure, and a two-party ownership transfer to an existing active member.

## Decision

### 1. Membership is a retained lifecycle record

Keep `shop_memberships` as the canonical shop-member relationship. A row represents one membership attempt/lifecycle and is never reused for a later rejoin.

- `barber_request` starts as `pending_approval`; the owner or an authorized manager may approve or reject it.
- `shop_invitation` starts as `pending_acceptance`; the invited barber must accept or decline it.
- Both successful paths transition the same membership row to `active`.
- Active membership is unique per `(shop_id, user_id)`; a user can have at most one unresolved membership request/invitation per shop.
- Rejected, withdrawn, cancelled and terminated rows remain as history. Rejoining creates a new `membership_id`.
- Membership authority is evaluated from current persisted state, not from client-supplied role fields or a stale JWT workspace claim.

### 2. Manager authority is separate from membership and assignment

Do not add `manager` to `shop_memberships.member_role`. An ordinary active barber membership remains a barber membership; a separate `shop_manager_grants` lifecycle record represents the additional permission.

- Only the current owner may create a manager invitation for an existing active barber member.
- The invited member must accept before the grant becomes active.
- Only the current owner may revoke a manager grant.
- Revocation ends the grant but does not terminate membership or change branch assignments.
- A manager grant is effective only while its linked membership remains active. Authorization queries must join both the active grant and active membership.
- A member cannot have simultaneous pending and active manager grants. Declined, revoked and cancelled grant rows are retained; a later invitation creates a new grant ID.
- A manager cannot appoint/revoke managers or initiate ownership transfer.

If a membership is terminated or voluntarily ended, its active or pending manager grant must be ended in the same shop event/projection transaction. Ownership-transfer acceptance also removes manager authority from the incoming owner and may create an active manager grant for the former owner if that outgoing role was selected.

### 3. Ownership transfer is its own two-party proposal

Use `shop_ownership_transfers` to retain proposals independently from membership history.

- Only the current owner may propose a transfer.
- The target must already have an active membership in the same shop. No implicit join or second membership is created.
- The target must accept. Decline, owner withdrawal and system cancellation are terminal recorded outcomes.
- Acceptance is one atomic shop event/projection transaction: promote the target membership to owner; demote the previous owner to barber; update `shops.owner_user_id` and `shops.owner_membership_id`; terminate any manager grant held by the incoming owner; and create a manager grant for the previous owner when the proposal selected `manager`.
- The previous owner remains a member; the proposal selects whether that membership is ordinary barber or manager.
- There can be only one pending transfer per shop. A pending proposal must be cancelled if either membership becomes ineligible or the owner changes before acceptance.

### 4. Audit, account deletion and branch-assignment boundaries

- Membership, manager-grant and ownership-transfer changes are events on the existing per-shop `ShopAggregate`; `shop_audit_events` remains the ordered audit projection.
- Database tables retain lifecycle records and actor/participant references use the existing null-on-account-deletion strategy. Account-deletion orchestration must cancel pending relationships and terminate non-owner memberships before removing credentials.
- A user who leaves or is removed loses manager authority and all future B2 branch assignments for that shop; the actual branch-assignment model and its audit lifecycle are a later B2 slice.
- Manager permission and barber-to-branch assignment are independent. This ADR does not add branch-assignment commands, publication eligibility, mobile coverage, discovery changes or map UI.
- Existing legacy `user_shop_memberships` is not reused; it remains untouched until a separate retirement decision.

### 5. Authorization boundaries

- Authentication establishes `user_id`; it does not prove shop authority.
- Each shop command loads current membership/manager state and checks the actor's role and the target's state server-side.
- Owners may perform owner-only operations. Managers receive only explicitly defined operational permissions. Ordinary barbers have no management authority.
- A manager cannot remove the owner or another manager. Only the owner can revoke manager grants. Ownership changes only through accepted transfer.
- Membership status transitions and the corresponding grant/transfer changes are emitted and projected atomically in the shop's ordered event stream.

## Data model

Migration: `server/migrations/20261219100000_b2_membership_lifecycle.sql`.

- `shop_memberships`: adds `cancelled` to retained terminal states and constrains pending statuses to their correct join origin. Existing active and pending uniqueness indexes remain authoritative.
- `shop_manager_grants`: links an invitation/grant lifecycle to an existing shop membership; the manager flag is not stored as a membership role.
- `shop_ownership_transfers`: records the previous owner, proposed existing member, outgoing-owner role, decision and terminal state; partial unique indexes limit unresolved proposals.
- Both new tables reference membership rows with `ON DELETE RESTRICT`; personal user/actor references can be nulled to retain history.

The schema provides foreign keys, state/timestamp checks and unique pending/current indexes. Domain commands and transactional projections remain responsible for checking membership status/role, current ownership, inviter authority and atomic multi-row updates. A persisted manager grant alone must never authorize a user whose membership is no longer active.

## Implementation status (2026-12-19)

The schema migration `server/migrations/20261219100000_b2_membership_lifecycle.sql` and the first membership workflow are implemented and locally verified on branch HEAD `24ed7cd357d4b0e4f50010176ce145d9775e75ac`.

Implemented workflow:
- The applicant must own a barber profile before submitting a request.
- A barber request creates a retained `shop_memberships` row in `pending_approval`.
- The shop owner can approve or reject the request. Approval activates the membership; rejection retains a terminal `rejected` record.
- The applicant can withdraw their own pending request; the terminal `withdrawn` record is retained.
- The owner can list pending requests; the query filters by the current owner identity.
- Domain events and transactional projections update `shop_memberships` and `shop_audit_events`.
- Duplicate pending/active requests are rejected, and a later rejoin uses a new membership ID.

Authenticated routes implemented:
- `POST /api/v1/shops/{shop_id}/join-requests`
- `GET /api/v1/me/shops/{shop_id}/join-requests`
- `POST /api/v1/me/shops/{shop_id}/join-requests/{membership_id}/approve`
- `POST /api/v1/me/shops/{shop_id}/join-requests/{membership_id}/reject`
- `POST /api/v1/shops/{shop_id}/join-requests/{membership_id}/withdraw`

**Local verification at the stated branch HEAD (2026-12-19):**
- `cargo test`: **111 passed, 0 failed, 1 ignored**.
- Dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records`: **1 passed, 0 failed**. The E2E applied the complete migration sequence and checked the join-request lifecycle and owner visibility.
- The test build emitted non-failing dead-code warnings for currently unused `AppError::BarberProfile`, `AccessError::{TenantContextRequired, MembershipNotFound}` and `Resource::BarberProfile`.

Review authorization is deliberately owner-only until manager-grant lifecycle and persisted manager authorization are implemented. Shop invitations/acceptance, manager invitation/acceptance/revocation, membership termination/voluntary leave and ownership transfer remain unimplemented. The product owner has paused further implementation; no next slice is authorized until explicitly resumed.

## Alternatives considered

- **Make manager a membership role:** rejected because manager is an additional permission for an existing barber, and revoking it must preserve the barber's membership and branch assignments.
- **Store join requests and invitations as unrelated tables:** rejected because both paths end in the same membership relationship and need the same uniqueness, termination and history rules. The origin/status pair is sufficient to distinguish the two entry paths.
- **Transfer by deleting/recreating owner memberships:** rejected because it loses stable membership history and makes branch assignment/audit references harder to preserve. Promotion/demotion of existing membership records is atomic.
- **Trust the JWT workspace or a role sent by the client:** rejected because role changes and membership termination must take effect immediately; shop authority is resource-specific and must be checked against current server state.

## Consequences and follow-up

- Remaining B2.2 implementation must add shop invitations, manager-grant lifecycle, membership termination/leave and ownership-transfer commands/events. Manager-authorized endpoints must wait until current persisted manager grants are checked.
- Projection updates for membership end, manager grant end and ownership transfer must be in the same database transaction as the audit sequence.
- Notifications are emitted only after successful state transitions; delivery retries/outbox integration are a separate concern and must not be mixed into domain authorization.
- Branch-assignment requests, assignment approval, discoverability, mobile coverage, and discovery composition remain later B2 work.
- No B3 services, B4 schedules, or B5 booking scope is introduced.

## Evidence

- `server/migrations/20261218190000_b2_shop_foundation.sql`
- `server/migrations/20261219100000_b2_membership_lifecycle.sql`
- `server/src/domain/shop/aggregate.rs`
- `server/src/domain/shop/events.rs`
- `server/src/application/shop_app.rs`
- `server/src/infrastructure/persistence/pg_shop_projection.rs`
- `server/src/infrastructure/persistence/shop_projection_e2e.rs`
- `server/src/transport/http/router/shop.rs`
- `docs/delivery/next-task.md`
