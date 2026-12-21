# ADR-0005 — Shop publication, visibility and reversible closure

- **Status:** Accepted
- **Date:** 2026-12-21
- **Scope:** B2 shop lifecycle
- **Related:** ADR-0003 — Shop membership, manager authority and ownership transfer

## Context

A shop is created as a private draft with one confirmed branch. Shop publication, public listing preference and temporary closure represent different business concepts and must not be conflated. Closing a shop must preserve its identity, branches, memberships, manager grants, assignments and audit history. Reopening must not silently publish a draft or bypass the normal discovery eligibility rules.

## Decision

### Separate lifecycle state from visibility preference

The ShopAggregate owns both:

- `status`: `draft`, `published` or `closed`.
- `public_visibility_enabled`: an independent owner-controlled preference.

A newly created shop is `draft`. The visibility preference currently starts as enabled, but a draft is not publicly discoverable. Only the shop owner may publish, change the preference, close or reopen the shop. Manager authority does not include these owner-only business controls.

Publishing transitions a draft to published. Repeating publication for an already published shop is an idempotent no-op. A closed shop cannot be published directly; it must first be reopened.

### Reversible closure

Closing a draft or published shop emits `ShopClosed` and records its previous state in the event. Reopening emits `ShopReopened` and restores that state:

- Draft → Closed → Draft
- Published → Closed → Published

A repeated close is an idempotent no-op. Reopening a shop that is not closed is rejected. Closure does not delete or terminate any shop records.

The owner may change the visibility preference while the shop is closed. This updates the preference only; the closed status continues to suppress public availability until the shop is reopened.

### Behavior while closed

A closed shop rejects new join requests, shop invitations and manager invitations; branch-management changes; and approval/acceptance transitions. Existing pending requests and invitations remain in history and may be rejected, declined, cancelled or withdrawn. Closing does not silently accept or delete pending work. Voluntary leave and membership termination remain available so members can resolve their relationships.

Ownership transfer acceptance is blocked while closed. Closed-shop ownership resolution for account deletion remains Support-assisted and deferred until the Backoffice policy is implemented.

### Discovery eligibility is separate

This lifecycle slice does not implement the public discovery query. A shop is eligible for public discovery only when all applicable conditions hold:

1. `status = 'published'`.
2. `public_visibility_enabled = true`.
3. It has a confirmed active branch.
4. That branch has at least one eligible barber: an active shop member with an explicitly approved active branch assignment and a listed public BarberProfile.

The branch-assignment lifecycle and unified shop/mobile discovery query will enforce the last conditions. Publishing alone does not make an unstaffed or privately listed shop discoverable.

## Implementation consequences

- ShopAggregate commands/events represent publication, visibility changes, closure and reopening.
- `ShopClosed` and `ShopReopened` carry the prior/restored state so event replay reconstructs the same lifecycle without inferring it from a mutable row.
- The existing `shops.status`, `shops.public_visibility_enabled` and `shops.closed_at` columns are reused; this slice requires no database migration.
- The custom shop projection updates the shop row and audit event in one transaction.
- The authenticated API exposes owner-controlled publish, visibility, close and reopen operations. The current shop summary includes `public_visibility_enabled`.
- Actual public search filtering remains a later unified-discovery responsibility.

## Verification

The branch adds aggregate tests for publication, independent visibility, closure/reopen restoration, owner-only control and closed-shop guards. The PostgreSQL/PostGIS E2E adds projection/audit verification and exercises the lifecycle through ShopApp. These additions are awaiting local verification; implementation is not recorded as test-passing until the local run succeeds.
