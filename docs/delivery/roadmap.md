# Barberaus Roadmap

This roadmap separates the confirmed V1 product from later product directions. It is not blanket authorization to implement every listed feature.

## Platform strategy

- **V1 client application:** Android and iOS.
- **Future barber/shop management system:** desktop and mobile.
- The future management system's user roles, app boundaries, deployment model, shared UI strategy, and precise desktop/mobile capabilities remain pending.
- The backend should remain independent of a particular client platform where practical.

## Milestones

| Milestone | Outcome | Scope/status |
|---|---|---|
| M0 — V1 foundation | Secure account access, complete client onboarding, persistent client profile, avatar and haircut preferences | Current priority |
| M1 — Client discovery | Real barber search, location-aware results, filters, barber profiles, persistent follows | Future; detailed specification required |
| M2 — Barber/shop operations | Barber and shop profiles, services, pricing, working hours, availability, management workflows | Future management-system scope; desktop + mobile target |
| M3 — Booking | Availability calculation, booking lifecycle, cancellation/rescheduling, client and barber views | Future; concurrency and business rules require specification |
| M4 — Engagement and administration | Notifications, reminders, moderation/approval, support and operational administration | Future; details pending |
| M5 — Production hardening | Platform release, monitoring, backups, security review, support and operational readiness | Applies to each release; V1 requirements still to be finalized |

## M0 — V1 foundation

The current V1 objective is a coherent client onboarding/profile experience on Android and iOS:

- Account signup, email verification, login, refresh, and logout.
- Client profile initialization, retrieval, and restoration.
- Avatar upload and retrieval.
- Haircut style catalog and persistent preferences.
- Complete onboarding progression and useful error/retry states.
- Native permission and media behavior on both target platforms.
- Release-level security, test, and device verification.

The exact mandatory registration/profile fields, minimum haircut selection count, location persistence requirement, account deletion behavior, and offline expectations require product-owner confirmation. Existing code behavior is not automatically final product policy.

## Explicitly deferred

Unless the product owner creates a new approved task, M0 does not include:

- Real barber discovery/search.
- Barber or shop management.
- Appointment/booking engine.
- Payments, subscriptions, commissions, or refunds.
- Push notifications and reminders.
- Desktop/web distribution of the client application.
- The future desktop/mobile management system.

## Release progression rule

A milestone advances only when its acceptance criteria are approved and supported by implementation and verification evidence. Roadmap placement alone does not authorize implementation.
