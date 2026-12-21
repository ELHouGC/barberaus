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
- A user who leaves or is removed loses manager authority and all current B2 branch assignments for that shop. Pending requests are cancelled and active assignments are ended in the same membership-termination event/projection transaction; assignment history is retained. See ADR-0006.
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

## Implementation status (2026-12-20)

The schema migration `server/migrations/20261219100000_b2_membership_lifecycle.sql` and first barber-request workflow are implemented and locally verified at code HEAD `24ed7cd357d4b0e4f50010176ce145d9775e75ac`.

### Barber-request workflow — locally verified

- Applicant must own a barber profile before submitting a request.
- Request creates a retained `shop_memberships` row in `pending_approval`.
- Owner approval activates membership; owner rejection records terminal `rejected`; applicant withdrawal records terminal `withdrawn`.
- Pending request listing is owner-filtered. Aggregate events and transactional projections update `shop_memberships` and `shop_audit_events`.
- Duplicate active/pending requests are rejected; rejoining uses a new membership ID.
- Routes:
  - `POST /api/v1/shops/{shop_id}/join-requests`
  - `GET /api/v1/me/shops/{shop_id}/join-requests`
  - `POST /api/v1/me/shops/{shop_id}/join-requests/{membership_id}/approve`
  - `POST /api/v1/me/shops/{shop_id}/join-requests/{membership_id}/reject`
  - `POST /api/v1/shops/{shop_id}/join-requests/{membership_id}/withdraw`

Local evidence at that code head: `cargo test` **111 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**.

### Shop invitation workflow — implemented and locally verified

Implemented and locally verified at code HEAD `7bee38ff1add131c0627f49f0c185d12f82b4112` (2026-12-20):
- Owner-only invitation creation for an existing account-owned barber profile, addressed by public `barber_id`. The server resolves the account from the canonical profile and does not trust a client-supplied user ID.
- The invitation creates a retained `shop_invitation` membership in `pending_acceptance`, recording the owner in `created_by_user_id`.
- Only the invited account may accept or decline. Acceptance transitions the membership to `active`; decline is retained as `rejected` with decision/end timestamps.
- Re-invitation after decline creates a new membership ID; existing membership history remains.
- Pending and active uniqueness checks are shared with the existing request path, preventing simultaneous requests and invitations or duplicate active membership.
- Added `GET /api/v1/me/shop-invitations`, a recipient-scoped inbox showing the pending invitations for the authenticated account; accepted or declined entries no longer appear.
- Added migration `server/migrations/20261220120000_b2_shop_invitation_inbox_index.sql` with a user-leading partial index for the pending-invitation inbox query.
- Added `ShopBarberInvited`, `ShopInvitationAccepted` and `ShopInvitationDeclined` domain events with transactional `shop_memberships` and `shop_audit_events` projection updates.
- Added authenticated routes:
  - `GET /api/v1/me/shop-invitations`.
  - `POST /api/v1/me/shops/{shop_id}/invitations` — body `{ "barber_id": "..." }`.
  - `POST /api/v1/me/shops/{shop_id}/invitations/{membership_id}/accept`.
  - `POST /api/v1/me/shops/{shop_id}/invitations/{membership_id}/decline`.
- Added aggregate tests and PostgreSQL/PostGIS E2E coverage for owner-only invitation, invitee-only response, profile resolution, recipient-only inbox visibility, inbox removal after acceptance, acceptance, decline, repeated-response rejection, cross-path uniqueness, re-invitation, timestamps and audit events.
- The user reported `cargo test`: **115 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E: **1 passed, 0 failed**.

### Manager-grant lifecycle — implemented and locally verified

Added after the verified barber-invitation workflow and locally verified at code HEAD `f733cd63c9aa8ca3bc4cfd20f966df8257aff313`:

- The owner can appoint an existing active barber member by inviting the member's public `barber_id`. The server resolves the account through the canonical barber profile and the aggregate checks for active membership in that shop.
- Only the invited account may accept or decline. The owner may cancel a pending manager invitation or revoke an accepted manager grant.
- Manager authority remains separate from `shop_memberships.member_role`; managers remain barber members. Shop summaries expose the effective `is_manager` capability.
- Authorization requires both an active manager grant and its linked active barber membership.
- Active managers may list and approve/reject barber join requests. They cannot issue barber invitations, appoint/revoke managers, manage branches or transfer ownership.
- Added an account-scoped manager-invitation inbox and owner-scoped current manager-grant listing.
- Added manager lifecycle domain events, aggregate commands, transactional manager-grant and audit projections, repository queries, DTOs, authenticated HTTP routes and problem-code mappings.
- Declined, cancelled and revoked grants are retained; later invitation attempts use new grant IDs.
- Added aggregate tests and expanded PostgreSQL/PostGIS E2E coverage for authorization, inbox scoping, lifecycle timestamps/audit rows, request approval/rejection and loss of authority after revocation.
- The user reported the complete `cargo test` suite: **119 passed, 0 failed, 1 ignored**; the dedicated PostgreSQL/PostGIS E2E: **1 passed, 0 failed**.

Membership termination/voluntary leave, the active member roster and two-party ownership transfer are implemented and locally verified at branch HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011` (2026-12-20).

### Membership termination and voluntary leave — implemented and locally verified

The current branch adds `TerminateMembership` and `LeaveShop` commands and a single `ShopMembershipTerminated` event. The event retains the membership row, ends any pending manager invitation (cancelled) or active manager grant (revoked), and cancels any pending ownership transfer targeting that member as part of one transactional projection/audit update. The added transfer-ID list has a serde default so previously stored membership-termination events remain readable.

- The owner or an active manager can terminate an active barber membership.
- A manager cannot terminate the owner or another active manager. The owner may terminate a manager; the active grant is revoked atomically with the membership.
- An active barber member can leave voluntarily, including an active manager. The member's own pending or active manager grant is ended as part of the same event.
- The owner cannot leave until ownership has been transferred.
- PostgreSQL/PostGIS E2E coverage exercises pending-transfer cancellation both when the proposed owner voluntarily leaves and when the owner terminates that member.
- The active member roster endpoint is available to the owner or an active manager and returns membership IDs, barber identity, role and effective manager status, so authorized management workflows can address specific memberships.
- Verified together with the ownership-transfer slice at HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011`: full `cargo test` **122 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS lifecycle E2E **1 passed, 0 failed**.

### Ownership transfer — implemented and locally verified

- Only the current owner can propose transfer to an existing active barber membership.
- The proposed owner receives a recipient-scoped inbox entry and alone may accept or reject; the current owner may withdraw while pending.
- Acceptance promotes the target's existing membership, demotes the previous owner's existing membership, and updates both `shops.owner_user_id` and `shops.owner_membership_id` in the same projection transaction.
- The previous owner becomes a barber or receives a manager grant as selected by the proposal. Any pending or active manager grant held by the promoted owner is cancelled or revoked during the same acceptance transaction.
- Rejected, withdrawn and membership-exit-cancelled proposals remain in `shop_ownership_transfers` history; a new proposal receives a new transfer ID. If the proposed owner leaves or is terminated before accepting, the pending transfer is cancelled in the same membership-termination projection transaction.
- Local verification is complete at HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011`: full `cargo test` **122 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS lifecycle E2E **1 passed, 0 failed**. The E2E exercises proposal, inbox, withdrawal, rejection, acceptance, projection updates, manager-grant cleanup, voluntary-leave cancellation and owner-termination cancellation.

## Alternatives considered

- **Make manager a membership role:** rejected because manager is an additional permission for an existing barber, and revoking it must preserve the barber's membership and branch assignments.
- **Store join requests and invitations as unrelated tables:** rejected because both paths end in the same membership relationship and need the same uniqueness, termination and history rules. The origin/status pair is sufficient to distinguish the two entry paths.
- **Transfer by deleting/recreating owner memberships:** rejected because it loses stable membership history and makes branch assignment/audit references harder to preserve. Promotion/demotion of existing membership records is atomic.
- **Trust the JWT workspace or a role sent by the client:** rejected because role changes and membership termination must take effect immediately; shop authority is resource-specific and must be checked against current server state.

## Consequences and follow-up

- Ownership transfer, membership termination/leave and roster implementation are locally verified at HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011`. The full backend suite reports 122 passed / 0 failed / 1 ignored, and the dedicated PostgreSQL/PostGIS lifecycle E2E reports 1 passed / 0 failed. Termination ends manager grants and cancels a pending transfer targeting the exiting member in the same shop event/projection transaction.
- Projection updates for membership end, manager grant end and ownership transfer must be in the same database transaction as the audit sequence.
- Notifications are emitted only after successful state transitions; delivery retries/outbox integration are a separate concern and must not be mixed into domain authorization.
- Branch-assignment lifecycle is now implemented in a follow-on B2 slice, pending local verification. Discoverability, mobile coverage and discovery composition remain later B2 work.
- No B3 services, B4 schedules, or B5 booking scope is introduced.

## Evidence

- `server/migrations/20261218190000_b2_shop_foundation.sql`
- `server/migrations/20261219100000_b2_membership_lifecycle.sql`
- `server/migrations/20261220120000_b2_shop_invitation_inbox_index.sql`
- `server/src/domain/shop/aggregate.rs`
- `server/src/infrastructure/persistence/pg_shop_projection.rs`
- `server/src/infrastructure/persistence/shop_projection_e2e.rs`
- `server/src/domain/shop/events.rs`
- `server/src/application/shop_app.rs`
- `server/src/infrastructure/persistence/pg_shop_projection.rs`
- `server/src/infrastructure/persistence/shop_projection_e2e.rs`
- `server/src/transport/http/router/shop.rs`
- `docs/delivery/next-task.md`
