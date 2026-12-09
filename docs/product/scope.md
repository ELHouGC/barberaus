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

## Explicitly outside V1

- Web or desktop release of the client application.
- Real-time or location-based barber discovery.
- Barber profiles and barber-side account management.
- Shop creation and management.
- Service catalog/price administration.
- Availability and appointment booking.
- Payments, deposits, refunds, commissions, or subscriptions.
- Push notifications and automated reminders.
- Full management dashboards and staff/branch administration.

## Future direction

A future barber/shop management system is intended for desktop and mobile. This is a confirmed platform direction, not an approved feature specification. Its detailed scope and architecture remain pending.

## Existing code is not automatically approved scope

The current repository contains demo discovery UI, some barber/shop/appointment domain scaffolding, desktop Tauri configuration, and Nominatim infrastructure. Their presence does not bring those capabilities into V1.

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
| Barber/shop roles and verification | Future; pending |
| Booking and cancellation rules | Future; pending |
