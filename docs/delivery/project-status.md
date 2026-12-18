# Barberaus — Project Status

**Snapshot date:** 2026-12-18  
**Main baseline:** `c8b9bec825e019cfca77cdbc167580a0b46636fd`  
**Merged milestones:** PRs #17–#21  
**Open implementation PRs:** [#22 — capability/workspace separation](https://github.com/ELHouGC/barberaus/pull/22); [#23 — initial barber profile creation/onboarding](https://github.com/ELHouGC/barberaus/pull/23), stacked on #22  
**Current priority:** reservations and their prerequisites — work arrangements, services, and availability  
**Deferred:** community sharing and feed expansion

This document separates repository state, user-reported verification, and pending work.

## Current implementation

| Area | Status | Evidence / boundary |
|---|---|---|
| Authentication and recovery | Implemented on main | Signup, verification, sessions, and profile recovery are integrated. Some worker restart/lease recovery checks remain deferred. |
| Client avatar lifecycle | Implemented on main | Cloudinary upload, replacement, crop metadata, and cleanup workflow integrated. User confirmed Android gallery save/re-crop flow. |
| Style preferences | Implemented on main | Database-backed haircut inspiration catalogue; durable preference is semantic tags. Asset licensing review remains. |
| Location resolution | Implemented on main | Nominatim reverse lookup, manual search, and Android location-permission path integrated. iOS device verification remains. |
| Barber discovery and follows | Merged in PR #17; read-model refactor in #21 | Public profile data is read from normalized `barber_profiles`; follow IDs live in the client profile projection. |
| Client Home / Profile Overview | Merged in PR #19 | Home / Discover / Profile shell and honest empty feed state. Rich social feed is not implemented. |
| Account/barber read-model separation | Merged in PR #21 | `AccountView` / `account_views` for account and client data; barber data remains normalized by `barber_id`. |
| Capability/workspace separation | Implemented in open PR #22 | Canonical ownership query, typed workspace session, protected switch endpoint. Open draft. |
| Initial barber profile/onboarding | Implemented in open PR #23 | Specialty catalogue, authenticated create/read API, short Vue onboarding, minimal Barber workspace, and switch back to Client. Open draft, stacked on #22. |
| Client feed refinement | In progress | Client avatar hydration and stale capability card fixes were pushed to PR #23. Latest changes still need the user's retest. |
| Shops, branches, and mobile coverage | Not implemented | Conceptual model and product rules exist; no first-class entities or membership/assignment schema. |
| Service management | Not implemented | No bookable-service catalogue or barber-owned service records yet. |
| Schedules and availability | Not implemented | No working-hour, exception, or slot-generation model. Nullable `barber_profiles.available` is not authoritative availability. |
| Reservations / appointments | Not implemented | No reservation schema, lifecycle API, conflict protection, or client/provider booking UX. This is the next priority. |
| Notifications/reminders for reservations | Not implemented | Reliability/channel/timing rules need design after lifecycle transitions. |
| Payments | Not implemented | Provider, deposits, settlement, commissions, refunds, and payment policy remain undecided. |
| Community sharing | Deferred | Direction documented; no publishing, posts, client-photo sharing, feed, likes, comments, or moderation implemented. |

## Verification evidence

- The user reports **100 Rust tests passing** after integrating the initial barber onboarding work.
- The user ran Android E2E and reported two regressions: saved client avatar not showing and stale “Become a Barber” capability card after returning from Barber workspace.
- Three focused fixes were pushed to PR #23 (see the [delivery handoff](next-task.md)). Verification of those latest commits is still pending.
- Do not attribute the 100-test result to commits pushed afterward unless the user reruns or confirms it covered them.
- No merge approval has been given for PRs #22 or #23. No GitHub Actions workflow is requested.

## Important domain foundation

The current inspected schema includes:

- `barber_profiles`: public profile, separate `barber_id`, optional unique owner `user_id`, specialties and listing state.
- `locations`: canonical PostGIS point records.
- `barber_location_assignments`: direct barber-to-location relation, including primary designation.
- `barber_specialties`: active catalogue for initial profile selection.
- `account_views`: account identity and client-profile projection.

It does not yet include:

- Shops, shop memberships, or shop-owned branches.
- Explicit barber-to-branch assignments.
- Structured mobile service-area coverage by commune/town.
- Bookable services, prices/currencies, durations, or branch/mobile service applicability.
- Schedules, time-off exceptions, slot calculation, or reservation holds.
- Reservations/appointments, lifecycle history, idempotency, or conflict prevention.

Do not treat `business_name` as a shop entity or `available` as schedule data. Do not store reservation data in `account_views`.

## Reservation-first roadmap

1. R0: product decisions and domain inventory.
2. R1: work arrangements — shops, authorized memberships, branches, barber-branch assignments, and mobile areas.
3. R2: service management — suggested/custom services, price/currency, duration, and delivery applicability.
4. R3: schedules and availability — weekly hours, exceptions, buffers, time zones, and slot calculation.
5. R4: reservation lifecycle — transaction-safe creation/confirmation, idempotency, cancellations, rescheduling, completion and no-show handling.
6. R5: client/provider booking and management UX.
7. R6: reliable notifications and reminders.
8. R7: payments and advanced operations after the booking loop is stable.

See [Reservations and Appointments](../product/specs/reservations-and-booking.md) for the discovery draft and [Community and Sharing](../product/specs/community-sharing.md) for deferred direction.

## Non-negotiable product boundaries

- One account retains both Client and Barber capabilities; workspace switching does not mutate either profile.
- A barber can work at multiple shops and also provide home visits; these are combinable.
- A barber must be assigned to each branch where they actually work.
- A mobile-only barber need not join a shop; customer destination is reservation-private.
- Specialties are not services. Service records define customer-bookable offerings.
- Published, locally discoverable, and bookable are different states.
- Profile-completion percentage is advisory; it is never a substitute for authorization or booking readiness.

Do not merge any PR without explicit product-owner approval.
