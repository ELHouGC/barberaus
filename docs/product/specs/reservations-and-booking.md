# Reservations and Appointments — B5 Future Scope

**Status:** Deferred until B2, B3, and B4 are complete. This is a lightweight placeholder for the B5 booking workflow, not an active design or implementation task. Detailed booking rules must be decided at B5, using the work-arrangement, service, and schedule models delivered in the earlier milestones.

## Agreed milestone order

| Milestone | Scope |
|---|---|
| **B2** | Shops, memberships, branches, mobile coverage |
| **B3** | Service catalogue and barber-owned service management |
| **B4** | Availability and schedules |
| **B5** | Booking workflow |
| **Later** | Payments, cancellations, reviews and business analytics |

## B5 outcome

When B2–B4 are usable, a client should be able to select an actual barber-owned service, choose an eligible delivery arrangement (a specific assigned shop branch or supported mobile area), see valid availability, and submit a reservation through a consistent client workflow. The provider needs a corresponding way to review/manage incoming and existing reservations.

These are target outcomes only. The exact booking request/confirmation behavior, lifecycle, capacity model, conflict policy, idempotency strategy, client eligibility, and UX are not decided here. They must be designed as B5 work rather than assumed during B2, B3, or B4.

## Domain boundaries to preserve

- Specialties are capabilities used for discovery; they are not bookable services.
- Service offering data belongs to B3. A barber-owned service is distinct from a specialty and must describe what a client can actually request.
- Schedules and availability belong to B4. The nullable `barber_profiles.available` field is not authoritative availability.
- Work arrangements belong to B2. Membership in a shop does not imply the barber works at every branch; explicit branch assignment is required.
- Shop delivery and mobile/home-visit delivery may coexist. A mobile-only barber does not need shop affiliation.
- The customer's exact destination for a home visit is private reservation data, not a public barber/work-arrangement address.
- Reservation data must not be placed in `account_views` or `barber_profiles`; use a dedicated domain/persistence model designed at B5.

## Explicitly later

Payments, cancellations, reviews, and business analytics are outside the initial B5 scope as currently planned. Community sharing is also deferred and has its own [Community and Sharing](community-sharing.md) document.

Do not implement reservation endpoints, slot holds, booking state machines, payment integration, cancellation policies, review systems, or booking UX before B5 is explicitly started.
