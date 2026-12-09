# Future Product Features — Not V1 Commitments

This document records the known future direction without authorizing implementation.

## Client discovery

Potential capabilities:
- Persisted location and search radius.
- Geocoding and nearby barber lookup.
- Search filters and service filters.
- Barber detail/profile view.
- Persistent follow/unfollow.

The existing discovery UI is local demo data. Search ranking, distance rules, location coverage, privacy, and data freshness require specification before implementation.

## Barber/shop management system

**Confirmed platform direction:** desktop and mobile.

Potential capabilities:
- Barber profile and service management.
- Shop creation and profile management.
- Staff/membership and permissions.
- Service pricing and duration.
- Opening hours and barber availability.
- Operational appointment management.

The exact roles (owner, manager, barber, staff, platform administrator), tenant boundaries, branch model, approval process, and desktop/mobile application architecture remain pending.

## Booking and appointments

Potential capabilities:
- Slot availability.
- Appointment request/confirmation.
- Conflict prevention.
- Cancellation and rescheduling.
- No-show and completion states.
- Client and barber appointment history.

Business rules for buffers, service duration, overlapping services, time zones, cancellation windows, deposits, and no-shows must be decided before implementation.

## Notifications and payments

Notifications/reminders and payment-related capabilities are future topics, not V1 requirements. Payment provider, payment ownership, commissions, refunds, deposits, and subscription model have not been decided.
