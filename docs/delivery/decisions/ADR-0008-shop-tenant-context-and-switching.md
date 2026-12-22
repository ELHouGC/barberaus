# ADR-0008 — Shop tenant context and multi-shop switching

- **Status:** Proposed — multi-shop product need is established; session and API contract require design review
- **Date:** 2026-12-22
- **Scope:** Barber workspace, shop-scoped management and authorization
- **Related:** ADR-0003 — Shop membership, manager authority and ownership transfer; ADR-0004 — Barber profile ownership and event-sourced lifecycle

## Context

A Barberaus account has one authenticated account identity and, at most, one owned BarberProfile. That barber may hold active memberships in multiple shops. Each membership has its own shop-scoped role and lifecycle; manager authority and branch assignments are separate shop relationships.

The application already distinguishes the broad `CLIENT` and `BARBER` workspaces through `active_workspace` in the access JWT and Redis refresh-session metadata. The existing workspace switch operation changes between those two experiences. It does not select a shop.

As B2 introduces multiple shops per barber, the barber-side management experience needs a way to work in the context of one selected shop without treating every shop as a new account or a new broad workspace. This is also an authorization boundary: selecting a shop in the UI must never itself grant access to that shop's records.

## Confirmed product and security invariants

1. **One account, one barber identity:** switching shops must not create another account or BarberProfile.
2. **Many independent shop memberships:** a barber may be an active member of multiple shops. Their owner/member status, manager grant and branch assignments are evaluated separately for each shop.
3. **Workspace and tenant are different concepts:** `CLIENT` and `BARBER` remain the broad application workspaces. A shop is a tenant/resource context within the `BARBER` workspace, not another `ActiveWorkspace` variant.
4. **Selection is not authorization:** a `shop_id` supplied by a route, request, client state or session claim identifies the requested shop only. The server derives `user_id` from authentication and checks current persisted membership and permissions for every shop-scoped operation.
5. **No cross-shop leakage:** shop-owned data and operations must always be scoped to the selected/requested `shop_id`. A valid membership in one shop grants no access to another shop.
6. **Shop roles are independent:** owner authority, active manager grants, ordinary membership and barber-to-branch assignments remain distinct. A branch assignment is not a manager permission.
7. **Global barber capabilities remain global:** the BarberProfile and its barber-owned mobile-service areas do not become shop-owned or change when the selected shop changes. A mobile-only barber must be able to use the Barber workspace without selecting a shop.
8. **Membership changes take effect:** a terminated/ended membership or revoked manager grant must immediately affect authorization, even when the client still has a previously selected shop.

## Proposed architecture direction

- Keep `ActiveWorkspace` limited to `CLIENT` and `BARBER`.
- Introduce an explicit selected-shop experience inside the Barber workspace, populated from shops in which the authenticated account currently has an eligible membership.
- Treat the selected `shop_id` as navigation/request context, never as a trusted role or authorization claim.
- For each shop-scoped command and read, resolve the authenticated account's current membership and applicable manager/owner authority against persisted state. Check branch assignment separately wherever the operation requires a barber to work at a particular branch.
- Keep global BarberProfile operations and mobile-area management available outside any shop context.
- Do not put shop, branch or membership data into `account_views`; retain the normalized shop projections and their existing aggregate ownership boundaries.

The exact transport and lifetime of the selected-shop context are intentionally not decided by this proposal. Evaluate:
- a request-scoped `shop_id` in shop-nested routes, with the selected shop remembered by the client for navigation;
- an explicit session-scoped selected shop, including whether it belongs in Redis refresh metadata and/or a signed access-token claim;
- behavior across refresh, logout, multiple devices/tabs, shop membership termination and manager-grant revocation;
- the response and recovery behavior when a selected shop is no longer accessible;
- the shop picker behavior for zero, one or multiple eligible memberships.

Do not add an `active_shop_id` token claim or a shop-switch endpoint merely by analogy with `active_workspace`; justify that choice against the authorization and session requirements first.

## Roadmap placement

This is a **B2-to-B3 boundary item** and a prerequisite for B3 shop/branch-scoped service management. It must not be postponed until after services or until immediately before booking.

After B2 backend acceptance, finalize the tenant-context and authorization contract before the B2 frontend integration pass. The selected-shop picker, shop switching/navigation and stale-context recovery should be integrated as part of that B2 frontend pass, alongside the shop workflows. Verify that all shop-scoped API operations enforce the authenticated account's current membership and permissions; implement any missing backend support before B3 begins.

This placement is earlier than the suggested point between services and reservations: B3 service offerings are expected to have branch applicability, and B4 schedules/availability also depend on shop/branch boundaries. Deferring context isolation until after B3 would force earlier service and scheduling APIs and screens to be retrofitted. The design belongs at B2 backend close-out; the user-facing selected-shop experience belongs in B2 frontend integration. This does not expand the currently active B2 mobile-area/API implementation task.

## Alternatives considered

1. **Treat each shop as another workspace.** Rejected as the default direction: `CLIENT`/`BARBER` describe the account's broad product experience, while a barber can belong to many shops and retain global barber capabilities outside any one shop.
2. **Trust the client-selected shop.** Rejected: client selection is mutable input and cannot prove membership, manager authority or branch assignment.
3. **Wait until booking (B5).** Rejected: B3 service applicability and B4 schedules already need shop/branch-scoped authorization and data isolation.

## Consequences and follow-up

- The existing Client/Barber workspace switching remains unchanged by this proposal.
- B2 membership and branch-assignment workflows remain the source of shop authority; no membership or assignment is created by switching context.
- A dedicated design pass must settle context transport/lifetime, shop-picker behavior, authorization middleware/application boundaries and tests before B3 shop-scoped service management begins.
- Add tests for membership in multiple shops, cross-tenant access denial, owner/manager/member permission differences, revoked/ended membership, branch assignment checks, mobile-only/global barber operations, and stale selected-shop recovery.
- This ADR remains **Proposed** until the product/engineering contract is explicitly reviewed and accepted.

## Evidence and references

- [Roadmap](../roadmap.md) — B2–B5 sequencing and B3/B4 shop-branch applicability.
- [Authentication and session architecture](../../architecture/authentication-and-sessions.md) — current `CLIENT`/`BARBER` workspace contract.
- [ADR-0003](ADR-0003-shop-membership-and-ownership-lifecycle.md) — per-shop membership and manager authority.
- [ADR-0004](ADR-0004-barber-profile-event-sourced-lifecycle.md) — one account-owned BarberProfile identity.
- [Become a Barber](../../product/specs/barber-onboarding.md) — multiple shop affiliations and independent branch assignments.
