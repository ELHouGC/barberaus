# Delivery Handoff — Reservations Take Priority

**Snapshot date:** 2026-12-18  
**Repository:** `ELHouGC/barberaus`  
**Main baseline:** `c8b9bec825e019cfca77cdbc167580a0b46636fd`  
**Current implementation branch:** `feat/barber-profile-creation`  
**Capability/workspace PR:** [#22](https://github.com/ELHouGC/barberaus/pull/22), draft  
**Barber onboarding PR:** [#23](https://github.com/ELHouGC/barberaus/pull/23), draft, stacked on #22  
**Documentation update branch:** `docs/reservations-priority-community-deferred`

## Current implementation and verification

- PRs #17–#21 are merged. PR #21 split account/client views from normalized barber profiles.
- PR #22 implements canonical barber ownership, typed `active_workspace`, protected workspace switching, and related client auth changes.
- PR #23 implements the initial owned barber-profile API, specialty catalogue, short Vue onboarding, minimal Barber workspace, and workspace return.
- The user reports **100 Rust tests passing** and has run Android E2E against the integrated onboarding.
- That Android run exposed two issues: the client avatar was not restored/displayed, and returning from Barber workspace left the stale “Become a Barber” card. Three targeted fixes have since been pushed to PR #23:
  - [Capability card reads current barber capability](https://github.com/ELHouGC/barberaus/commit/6762a97c4ed83ecf42f4ace3e23d062b72ef42d8)
  - [Refresh client profile on workspace return](https://github.com/ELHouGC/barberaus/commit/eb0293b7becb808003062af4a1fe6736b387f9fb)
  - [Refresh client profile after onboarding](https://github.com/ELHouGC/barberaus/commit/cab63b70ed7733a2c52d97852147675ee5586d5b)
- The user has not yet reported verification of those three latest fixes. Do not claim they pass E2E or client build until confirmed.
- No PR has been merged by this handoff. No CI workflow is requested.

## Product invariants

1. Every account starts in Client workspace. Becoming a barber adds capability to the same account.
2. Barber capability is canonical ownership through `barber_profiles.user_id = authenticated_user_id`; active workspace is separate session context.
3. One account owns at most one barber profile in this V1.
4. Initial barber onboarding stays short: public display name, one or more standardized specialties, review and create.
5. Multiple shop affiliations and home visits can be combined. A barber must be assigned to the specific shop branches where they work.
6. A mobile-only barber does not need a shop. Customer destination data is private to an individual home-visit reservation.
7. Specialties are not bookable services. A service has its own price, currency, duration, active state, and delivery applicability.
8. Published, discoverable, and bookable are separate readiness states.

## Immediate targeted regression check

Retest the latest PR #23 commits on Android:

- Client avatar is visible in the client shell and profile after onboarding.
- Client → Barber → Client returns to the client feed with the correct capability card.
- The barber capability card says “Switch to Barber” for an account that owns a barber profile, not “Become a Barber”.

Then record the local client build and Android E2E results. The earlier 100-test result is user-reported; whether it includes the three newest UI fixes is not established.

## New product priority — reservations and related functionality

The community feature is deliberately deferred. The next major delivery target is a working reservation journey, including the foundations that make a reservation truthful and safe:

1. **R0 — Product/domain design:** agree reservation behavior and identify the authoritative capacity owner.
2. **R1 — Work arrangements:** shops, authorized memberships, branches, explicit barber-branch assignments, and mobile coverage.
3. **R2 — Services:** suggested/custom offerings, price/currency, duration, service activation, and branch/mobile applicability.
4. **R3 — Availability:** schedules, exceptions, buffers, slot calculation, time zones, and booking horizon.
5. **R4 — Reservations:** lifecycle, idempotent submission, transaction-level double-booking prevention, cancellation and rescheduling.
6. **R5 — Client/provider UX:** service selection, slot selection, reservation management, and barber agenda.
7. **R6 — Notifications/reminders:** reliable post-commit delivery.
8. **R7 — Payments:** only after the booking loop is stable and commercial rules are decided.

Read [Reservations and Appointments](../product/specs/reservations-and-booking.md) before coding. It is a discovery draft, not a finalized API/schema contract.

## Known repository foundation and gaps

- `barber_profiles` is the canonical public barber profile.
- `locations` stores PostGIS points; `barber_location_assignments` directly associates a barber with locations.
- There is no first-class shop, shop membership, shop branch, barber-branch assignment, service, schedule, availability, or reservation schema in the inspected migration set.
- `barber_profiles.available` is nullable and cannot be used as real-time slot availability.
- `barber_profiles.business_name` is only a string, not a shop entity.
- Account/client projections remain in `account_views`; reservation data must not be added to that JSONB payload.

## Deferred community-sharing direction

The recommended direction is documented in [Community and Sharing](../product/specs/community-sharing.md). It records barber portfolio posts, client-shared haircut photos, feeds, interaction, privacy/consent, moderation, and media ownership as future scope. Do not implement these before the reservation journey unless reprioritized explicitly.

## Working rules

- Keep milestones narrow. Inspect actual migrations, APIs, and persistence before design or code.
- Separate confirmed product rules, proposals, and unresolved decisions.
- Do not infer services, hours, booking slots, prices, or ratings from specialty or the nullable `available` flag.
- Use database-level protection for reservation conflicts; a client-side slot check is not sufficient.
- Report implemented and verified states separately.
- No GitHub Actions/minute consumption unless requested.
- No PR merge without explicit product-owner approval.
