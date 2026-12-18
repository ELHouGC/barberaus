# Reservations and Appointments — Product and Domain Direction

**Status:** Priority product workstream. This is a discovery/design draft. It separates existing facts, recommended direction, and unresolved product decisions. It is not yet an approved API or database schema and does not authorize implementation of unspecified behavior.

## 1. Objective

Enable a client to reserve a real barber service at an eligible shop branch or through a barber's home-visit service. The system must show only slots that can actually be reserved, prevent overlapping commitments, preserve an auditable appointment lifecycle, and give both the client and service provider a clear way to manage the reservation.

Use **reservation** as the customer-facing term in this document. Whether the internal aggregate and API use `appointment`, `booking`, or `reservation` remains a naming decision.

## 2. Current repository facts and constraints

The current repository provides:

- Client accounts and client-profile state.
- Barber profiles identified by `barber_id`, with optional account ownership through `barber_profiles.user_id`.
- Barber discovery and follow/unfollow.
- PostGIS `locations` and direct `barber_location_assignments`.
- A starter specialty catalogue. Specialties describe expertise; they are not bookable services.
- A nullable `barber_profiles.available` field. It is not a schedule and cannot prove that a specific time slot is free.

The current schema does **not** contain first-class shops, shop memberships, shop branches, barber-to-branch assignments, service offerings, service prices/durations, working schedules, availability exceptions, or reservations/appointments.

Important constraints from the existing product direction:

- A barber can work at multiple shops and can also provide home visits. These arrangements may be combined.
- Membership in a shop does not mean the barber works at every branch. Branch assignment must be explicit.
- A mobile-only barber does not need a shop.
- The client's discovery location is transient. The customer's precise home-visit destination belongs to an individual reservation and must not become a public barber address.
- A published barber profile is not automatically discoverable or bookable. Readiness is based on explicit service-delivery and booking rules, not a completion percentage.
- The existing `business_name` string is not a shop entity, and the existing direct location assignment is not a shop/branch model.

## 3. Recommended end-to-end client journey

Proposed flow:

1. Discover a barber and open the barber's public profile.
2. Review the barber's actual active service offerings, prices, durations, and delivery options.
3. Choose the service or service combination supported by the MVP.
4. Choose the delivery mode:
   - **At a shop:** select an active branch where the barber is explicitly assigned and the service is offered.
   - **Home visit:** select or confirm a customer destination that is inside the barber's supported service coverage.
5. Select a date and a slot returned by the availability engine.
6. Review the service, provider, delivery location, time, duration, price, and cancellation terms.
7. Submit the reservation and receive an authoritative result.
8. View and manage the reservation from the client's upcoming/past reservations area.

Do not let the client book from a social post or a static availability badge. All entry points must resolve to the same reservation API and server-side validation.

## 4. Service model — a prerequisite, not a specialty

A **specialty** is a barber capability used for discovery and filtering. A **service** is a specific offering a customer can request.

Recommended service capability:

- Barber-owned service record with a stable identifier.
- Name and customer-facing description.
- Optional link to one or more specialties for categorization/filtering; this must not make the specialty itself bookable.
- Explicit active/inactive state.
- Duration in minutes.
- Price represented as an exact monetary amount plus an ISO currency code; avoid floating-point money.
- Delivery applicability: shop-based, mobile/home visit, or both.
- Where relevant, explicit branch applicability. A service is not automatically offered at every shop branch.
- Optional preparation/cleanup buffer, only after the product owner approves how buffers affect slot calculation.
- Stable ordering and localized catalogue/template support, if suggested services are offered.

Recommended creation UX: the barber can select a suggested service template and adjust the customer-facing fields, or create a custom service. The template is a starting point, not a restriction on the barber's actual service menu.

**Pending:** whether one reservation may contain multiple services, whether custom services are enabled in the first release, whether price/duration can vary by branch or delivery mode, and whether a barber can offer a quote-based service.

## 5. Work arrangements and service delivery

Reservation eligibility depends on an actual delivery path.

### Shop appointment

A shop appointment requires:

- An active shop.
- An active/authorized barber membership.
- An active branch belonging to that shop.
- An explicit assignment showing that the selected barber works at that branch.
- The selected service being offered at that branch.
- A valid schedule and available capacity for that barber at the requested time.

The shop is the business identity; the branch owns its physical location. Do not duplicate the branch address on every barber profile.

### Home visit

A home-visit reservation requires:

- The barber has enabled mobile service.
- The destination falls inside the barber's configured administrative-area coverage.
- The selected service is offered for mobile delivery.
- The requested time is feasible under the barber's availability and any later travel-time rules.

Collect the customer's exact destination as part of the reservation. Keep it private to the reservation participants and authorized operators. Do not expose it on the barber's public profile or discovery results.

**Pending:** whether a home-visit MVP requires a map pin, an address plus locality, or both; when the exact address is disclosed to the barber; whether contact/arrival notes are needed.

## 6. Availability and slot calculation

A slot is reservable only when the complete requested service duration fits in an eligible working window and does not overlap another blocking commitment.

The availability engine will eventually need to consider:

- Barber working hours, scoped appropriately to the selected branch or mobile work.
- Shop opening hours and branch closures.
- Barber breaks, leave, one-off time off, holidays, and exceptions.
- Service duration and approved preparation/cleanup buffers.
- Existing confirmed reservations and any pending reservation holds.
- Booking lead time and maximum advance-booking horizon.
- The selected shop branch or mobile delivery path.
- Applicable time zone and local daylight-saving transitions.
- Mobile travel time or geographic feasibility if included in the selected release.

Recommended rule: store reservation instants in UTC and retain the applicable IANA time-zone identifier for interpreting local schedules and presenting local times. The scheduling authority and time zone should be tied to the relevant branch or service context, not inferred from the customer's device alone.

Do not treat `barber_profiles.available` as a substitute for these schedules.

**Pending:** weekly schedule ownership (barber vs branch vs combined), slot granularity, minimum lead time, booking horizon, buffer defaults, mobile travel-time handling, and whether manual/offline commitments must block online slots.

## 7. Reservation lifecycle

Candidate lifecycle for discussion:

- `REQUESTED` — client submitted a request awaiting provider decision.
- `CONFIRMED` — reservation is accepted and occupies the barber's capacity.
- `DECLINED` — provider declined the request.
- `CANCELLED` — reservation cancelled under the applicable policy.
- `COMPLETED` — service was delivered.
- `NO_SHOW` — a participant did not attend or the service could not proceed.
- `EXPIRED` — a request or temporary hold expired without confirmation.

This is a candidate vocabulary, not a finalized state machine.

Two main booking modes are possible:

1. **Instant confirmation:** the server confirms immediately after an atomic availability check.
2. **Request and accept:** the client submits a request; the barber confirms or declines it before it becomes a committed appointment.

The first-release mode must be chosen explicitly. A hybrid per-barber setting may be considered later, but should not be introduced without a clear UX and concurrency model.

For every transition, define who may perform it, which prior states are accepted, whether capacity is released, and which notifications/audit records are produced. A cancellation or reschedule must be a state transition, not silent mutation of historical facts.

## 8. Conflict prevention and transaction integrity

An availability search is advisory: two clients may view the same slot concurrently. The create/confirm operation must be authoritative.

Required invariants:

- A barber cannot be committed to overlapping appointments across two shops or between shop and mobile delivery.
- A retry must not create duplicate reservations.
- Concurrent requests for the same remaining capacity must not both succeed.
- Rescheduling must not release the old slot until the new slot is secured.
- Expired requests/holds must release capacity deterministically.
- Historical price, currency, service name, duration, delivery mode and location context must remain explainable even if the live service definition later changes.

Recommended design direction: enforce conflict prevention in PostgreSQL inside a transaction, with a database-level overlap constraint or an equivalent serialized resource-locking strategy. Do not rely on a client-side disabled button or a check-then-insert query without concurrency protection. The exact constraint/locking mechanism depends on whether capacity is one barber per interval, whether services can require multiple staff/resources, and how pending requests hold time.

Use an idempotency key or equivalent request identity for reservation submission so network retries do not create duplicates.

## 9. Reservation records and historical snapshots

The eventual persisted reservation needs to identify, at minimum:

- Client account and barber profile.
- Selected service line(s) and immutable snapshots of the agreed name, price, currency, and duration.
- Selected delivery mode.
- Shop/branch reference for shop delivery, or private customer destination data for home visits.
- Start/end instants and the relevant time-zone context.
- Lifecycle status and transition timestamps.
- Creation source and idempotency identity.
- Any agreed customer/provider notes, with visibility and retention rules.
- Cancellation/reschedule reasons where required by policy.

Do not put reservations into `account_views` or `barber_profiles`. Use normalized reservation records and dedicated query paths/read models when actual query requirements justify them. The existing CQRS style should not be copied blindly: choose transactional persistence based on reservation invariants and preserve an auditable lifecycle.

## 10. Barber and shop management journey

The provider needs an operational view, not only a public profile:

- Upcoming, pending (if request/accept mode is selected), completed, cancelled, and past reservations.
- Calendar/day agenda with branch or mobile context.
- Reservation detail with client, service, price, duration, time, delivery location, and notes allowed for that role.
- Confirm/decline, cancel, and reschedule actions according to authorization and policy.
- Mark completed or no-show with an auditable transition.
- Clear availability exceptions and a way to close slots when the barber is unavailable.

The first implementation should be limited to the roles and workspace actually supported by the existing authorization model. Shop-owner/manager actions must not be inferred from barber membership; shop roles and permissions need their own decision.

## 11. Notifications and payments

### Notifications

Reservation notifications are part of a usable booking workflow. The design should include reliable confirmation/decline/cancellation/reschedule messages and reminders. Delivery channels (push, email, SMS), reminder timing, retries, preferences, and outbox requirements remain to be specified.

A notification failure must not silently undo a confirmed reservation. Persist the reservation transition first and deliver messages reliably afterward.

### Payments

Do not make an online payment provider a prerequisite for the first reservation-domain design. Payment method, deposits, prepayment, refunds, commissions, provider onboarding, and subscriptions require separate commercial and compliance decisions.

The MVP may need a clearly communicated pay-at-venue / pay-on-arrival policy, but that is **pending product approval** and must not be assumed by implementation.

## 12. Suggested delivery sequence

1. **R0 — Product rules and domain inventory:** settle booking mode, participants, capacity owner, services, location modes, cancellation/reschedule policy, time-zone handling, and MVP boundaries.
2. **R1 — Work arrangements:** model shops, authorized memberships, branches, barber-to-branch assignments, and mobile coverage. Reuse the existing PostGIS location foundation without treating direct barber-location rows as a shop model.
3. **R2 — Service management:** suggested/custom services, price/currency, duration, active state, and delivery/branch applicability.
4. **R3 — Schedules and availability:** weekly hours, exceptions, buffers, slot calculation, booking horizons, and explicit availability responses.
5. **R4 — Reservation lifecycle:** create/confirm/decline/cancel/reschedule/complete/no-show with transaction-level conflict prevention and idempotency.
6. **R5 — Client and provider UX:** service selection, date/time selection, reservation management, barber calendar/agenda, and empty/error states.
7. **R6 — Reliable notifications:** transition-driven notifications and reminders with retry/outbox behavior.
8. **R7 — Payments and advanced operations:** only after the booking loop is stable and the commercial model is decided.

The exact implementation order may adjust after R0, but work-arrangement, service, and availability foundations must support booking rather than be built as unrelated profile-completion projects.

## 13. Decisions required before implementation

The first R0 design review must settle:

- Instant confirmation or request-and-accept for the initial release.
- Whether a client must have a Barberaus account to reserve.
- Whether one reservation can contain multiple services.
- Who controls schedule ownership and branch opening-hour constraints.
- Whether service price and duration vary by branch or delivery mode.
- Whether pending requests temporarily block the slot and for how long.
- Cancellation and rescheduling permissions, deadlines, and consequences.
- No-show/completion rules and whether only a barber can mark completion.
- Whether mobile reservations require a map pin, textual address, or both.
- Whether travel buffers are required in the first mobile release.
- MVP payment expectation and wording.
- Shop owner/manager authorization boundaries for booking operations.
- Required notifications and reminder channels.

These are product decisions, not details to be silently guessed in code.

## 14. Explicit priority and non-goals

Reservations and the supporting service, work-arrangement, and availability foundations are the next major product priority.

Community sharing, feed publishing, client photo sharing, likes/comments, messaging, stories, recommendation ranking, identity verification, deposits/online payment, subscriptions, and advanced business analytics are not part of the initial reservation milestone unless separately approved.

See [Community and Sharing — Deferred Product Direction](community-sharing.md) for the recorded community roadmap.
