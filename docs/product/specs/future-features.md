# Future Product Features — Prioritized Direction

This document records the agreed order of future barber-platform work. It does not authorize implementation outside the active milestone.

## Intended barber-platform roadmap

| Milestone | Scope |
|---|---|
| **B2** | Shops, memberships, branches, mobile coverage |
| **B3** | Service catalogue and barber-owned service management |
| **B4** | Availability and schedules |
| **B5** | Booking workflow |
| **Later** | Payments, cancellations, reviews and business analytics |

### B2 — Work arrangements

First-class shops and shop-owned branches; authorized barber memberships; explicit barber-to-branch assignments; mobile coverage by supported commune/town IDs. A barber may belong to several shops and also provide home visits. A mobile-only barber does not need a shop.

### B2 backend finalization — shop tenant context

Before building shop/branch-scoped service management, add the selected-shop context and tenant-authorization foundation inside the existing Barber workspace. A barber may belong to multiple shops, but a shop selection is not an authorization grant; every shop-scoped operation must validate current membership and permissions. Finalize the context contract and backend tenant enforcement as part of B2 backend finalization, before backend acceptance; integrate the selected-shop experience during the subsequent B2 frontend pass, before B3 service workflows. See [ADR-0008](../../delivery/decisions/ADR-0008-shop-tenant-context-and-switching.md).

### B3 — Services

A service catalogue and barber-owned offerings, distinct from specialties. The eventual service records need customer-facing identity, price/currency, duration, active state, and applicable shop branches or mobile delivery. Detailed fields and editing workflows will be designed in B3.

### B4 — Availability and schedules

Working schedules, exceptions, branch constraints, and authoritative availability. The nullable `barber_profiles.available` flag is not a schedule and must not be used as a source of bookable slots.

### B5 — Booking workflow

The client-facing reservation journey and provider-side reservation management are later, after B2–B4 foundations are usable. Detailed booking rules and lifecycle will be designed at B5; they are not the current task.

## Later: commercial, reputation, and community features

Payments, cancellations, reviews, business analytics, and community sharing are later scope. Community sharing may include barber portfolio posts, client-shared haircut photos, feeds, reactions/comments, privacy/consent, media ownership, and moderation. See [Community and Sharing](community-sharing.md).

## Other future areas

Advanced discovery ranking, personalization, expanded shop roles, inventory, payroll, and multi-resource scheduling require separate product decisions and should not expand B2–B5 without approval.
