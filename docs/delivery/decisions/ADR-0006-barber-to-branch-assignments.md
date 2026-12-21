# ADR-0006 — Barber-to-branch assignments

- **Status:** Accepted
- **Date:** 2026-12-21
- **Scope:** B2 shop staffing and branch eligibility
- **Related:** ADR-0003 — Shop membership, manager authority and ownership transfer; ADR-0005 — Shop publication, visibility and reversible closure

## Context

A shop may operate several physical branches, and one barber may work at more than one branch. Membership establishes the barber's relationship with the shop, but it does not prove that the barber is assigned to a particular branch. Public discovery requires an explicit approved assignment for the branch being discovered.

Branch assignments are shop-scoped relationships. They must not be duplicated in BarberProfileAggregate or conflated with manager permission.

## Decision

### 1. Assignment belongs to an active shop membership and branch

- A member with an account-owned BarberProfile may request assignment to an active branch in a shop where they have an active membership.
- The owner membership is eligible too; the account still owns a BarberProfile even though its shop membership role is `owner`.
- One member may have multiple assignments across the shop's branches.
- There may be only one pending or active assignment for a given `(shop_id, membership_id, branch_id)`. Re-requesting after a terminal outcome creates a new `assignment_id`.
- Assignment records reference the canonical shop membership and branch. The barber identity is resolved through that membership's user account and the canonical BarberProfile projection.

### 2. Retained assignment lifecycle

The assignment status values are:

- `pending_approval`: member request awaits review.
- `active`: owner or active manager explicitly approved it.
- `rejected`: reviewer rejected the pending request.
- `withdrawn`: member withdrew their pending request.
- `cancelled`: request was invalidated by branch deactivation or membership termination.
- `ended`: an active assignment was voluntarily ended or removed by shop management.

Terminal rows are retained. A later request creates a new assignment ID; historical rows are never reused.

### 3. Review and ending authority

- Only the member associated with an active membership may request an assignment or withdraw their own pending request.
- The owner or an active manager may approve or reject pending assignment requests.
- The member may end their own active assignment.
- The owner or active manager may end an ordinary barber's active assignment.
- A manager cannot end the owner's or another manager's assignment. The owner retains that authority.
- Assignment management is separate from branch creation/deactivation and separate from manager appointment/revocation.

### 4. Branch and shop lifecycle interactions

- A request can target only an active branch. A closed shop rejects new assignment requests and approval transitions.
- When a branch is deactivated, pending requests for that branch are cancelled in the same ShopBranchDeactivated projection transaction.
- Existing active assignments remain retained as `active` while a branch is deactivated. They are excluded from discovery because the branch itself is inactive. Re-activating the branch restores their eligibility without creating new assignment records.
- While a shop is closed, pending assignments may still be rejected or withdrawn, and active assignments may still be ended. Closure itself does not delete or end assignments.

### 5. Membership exit is atomic with assignment cleanup

A ShopMembershipTerminated event carries the IDs of pending assignments to cancel and active assignments to end. The custom projection updates the membership, manager grants, pending ownership transfer and branch assignments in one database transaction before adding the shop audit event.

The new assignment ID arrays use serde defaults in ShopEvent so previously persisted ShopMembershipTerminated and ShopBranchDeactivated payloads remain readable after this event-shape extension.

### 6. Data and discovery boundaries

- `shop_branch_assignments` references `shop_memberships` and `shop_branches` with composite shop-scoped foreign keys.
- A partial unique index prevents duplicate pending/active assignments for the same member and branch while retaining terminal history.
- Assignment rows and assignment audit events are projections of ShopAggregate events; they are not independent write models.
- Public discovery still requires: published shop, enabled visibility, active confirmed branch, active shop membership, active approved assignment to that branch, and a listed public BarberProfile.
- The assignment lifecycle does not implement the final unified shop/mobile discovery query or mobile coverage.

## API

- `POST /api/v1/shops/{shop_id}/branches/{branch_id}/assignments` — active member requests assignment.
- `GET /api/v1/me/shops/{shop_id}/branch-assignments` — owner/active manager reads assignment records and history.
- `GET /api/v1/me/shops/{shop_id}/my-branch-assignments` — member reads their own assignment history.
- `POST /api/v1/me/shops/{shop_id}/branch-assignments/{assignment_id}/approve` or `/reject`.
- `POST /api/v1/shops/{shop_id}/branch-assignments/{assignment_id}/withdraw`.
- `POST /api/v1/shops/{shop_id}/branch-assignments/{assignment_id}/end` — member self-end or authorized shop-management end.

## Verification boundary

The assignment slice is locally verified. The user reported the full `cargo test` suite at parent commit `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`: **132 passed, 0 failed, 2 ignored**. The dedicated Shop/PostgreSQL/PostGIS E2E initially exposed a stale audit-count expectation because assignment membership termination adds one retained termination event. The expected audit count and affected event indexes were corrected in commit `72b0251a57ce4670816737b632e1da03950106c7`. After pulling that correction, the user reran the dedicated E2E on the corrected branch HEAD: **1 passed, 0 failed** (84.57 seconds). The full suite preceded this test-only assertion correction; the targeted E2E passed on the corrected code/test HEAD.
