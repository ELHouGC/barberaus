# Product Scope and Release Boundaries

## Confirmed V1 scope

V1 is the **client mobile application**, targeting Android and iOS only.

Its purpose is to deliver a coherent client account and onboarding experience that persists useful client profile information:
- Signup and email verification.
- Login, refresh, and logout.
- Client profile initialization and restoration.
- Avatar capture/selection, crop, upload, and retrieval.
- Haircut inspiration catalog and persisted preferences.
- Complete, recoverable onboarding navigation.
- Appropriate validation, loading, failure, retry, and permission states.

The exact mandatory profile fields and the location step's final behavior still require product-owner confirmation.

## Outside the V1 customer-app release boundary

The following are not V1 customer-app acceptance requirements. Some are separately approved workstreams with their own delivery order:

- Web or desktop distribution of the customer-facing client application.
- Barber/shop management frontend and multi-shop switching UX (B2 frontend integration, after B2 backend acceptance).
- Barber-owned service catalogue and pricing (B3).
- Availability and schedules (B4).
- Reservation and booking lifecycle (B5).
- Payments, deposits, refunds, commissions and subscriptions (later).
- Full Backoffice workflows, analytics and community-sharing/publishing features (later).

The customer-facing discovery flow is implemented on the main branch. The B2 backend extends eligibility to published shop branches and barber-selected mobile-service areas. Durable notification inbox/outbox foundations and inbox APIs are also in B2; real-time and mobile push delivery remain outstanding.

## Future direction

The barber/shop management system is an approved staged programme for desktop and mobile. B2 currently implements its backend foundation (shops, branches, memberships, manager grants, ownership transfers, branch assignments, mobile-service areas and unified discovery). The management frontend integration follows B2 backend acceptance. B3 services, B4 availability/schedules and B5 booking follow in the agreed order. This programme is separate from V1 customer-app acceptance.

## Existing code is not automatically approved scope

The repository contains implemented customer discovery, barber profile workflows and substantial B2 shop/membership backend functionality. The presence of code alone does not make later B2–B5 work part of V1 acceptance; use the approved milestone roadmap to determine delivery scope.

## Product decision status

| Topic | Status |
|---|---|
| V1 client platforms: Android and iOS | Confirmed |
| Future management platform: desktop and mobile | Confirmed |
| Mandatory registration/profile fields | Pending confirmation |
| Minimum haircut selections | Pending confirmation |
| Whether location must be saved in V1 | Pending confirmation |
| Offline behavior | Pending |
| Account deletion and data retention | Pending |
| Barber/shop roles and verification | B2 domain/workflows are in active backend implementation; selected-shop context and complete cross-tenant authorization remain outstanding |
| Booking and cancellation rules | Future; pending |
