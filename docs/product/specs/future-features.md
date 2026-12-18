# Future Product Features — Prioritized Direction

This document records product direction and does not, by itself, authorize implementation.

## Priority: reservations and appointments

Reservations are the next major product workstream. The work includes the prerequisites that make a booking valid:

- Work arrangements: authorized shop memberships, shop branches, explicit barber-to-branch assignments, and mobile/home-visit coverage.
- Bookable service management: suggested/custom services, price and currency, duration, activation, and delivery/branch applicability.
- Working schedules, exceptions, buffers, time-zone handling, and truthful slot availability.
- Reservation request/confirmation, conflict prevention, idempotency, cancellation, rescheduling, completion, no-show handling, and reservation history.
- Client booking UX and barber/provider reservation management.
- Reliable confirmation and reminder notifications.

The detailed design is in [Reservations and Appointments](reservations-and-booking.md). Its key business rules remain pending product decisions; do not invent them during implementation.

## Later: community and sharing

Community sharing is deliberately deferred until the reservation journey is usable and reliable.

The recommended direction includes barber portfolio posts, client-shared haircut/experience photos, following and explore feeds, optional interactions, privacy/consent, media ownership, moderation, reporting, and notifications. It is not part of the reservation MVP and must not be implemented ahead of the booking priority without explicit reprioritization.

See [Community and Sharing](community-sharing.md).

## Other future areas

### Client discovery
- Persisted location and search radius, if later approved.
- Advanced search filters and matching.
- Rich barber detail/profile view.

Current client discovery uses transient confirmed location and the existing nearby-barber query. Do not change location persistence as a side effect of reservation work.

### Payments and commercial model
Payment method, deposits, prepayment, commissions, refunds, settlement, provider onboarding, and subscriptions require separate commercial, legal, and operational decisions. Keep them outside the first reservation foundation unless explicitly approved.

### Advanced barber/shop operations
Staff management, advanced owner/manager roles, analytics, inventory, payroll, and multi-resource scheduling should follow the validated reservation flow.
