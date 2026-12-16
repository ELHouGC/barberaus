# Barberaus — Project Status

**Snapshot date:** 2026-12-16  
**Main baseline:** `85ab4c3100ca41606557a15cbd3efed1f2bfa345`  
**Merged milestones:** [#17 — barber discovery and follows](https://github.com/ELHouGC/barberaus/pull/17), [#18 — client-first account and publication decision](https://github.com/ELHouGC/barberaus/pull/18)  
**Open feature PR:** [#19 — initial Client Home and profile navigation](https://github.com/ELHouGC/barberaus/pull/19), draft, not merged  
**Next mission:** Become a Barber — begin with capability ownership and session-context separation.

This document distinguishes repository state, user-reported checks, and work still pending. A successful check on an earlier branch is not attributed to a later PR.

## Confirmed product decisions

- Every account starts with the client experience. Becoming a barber adds a capability to the existing account; it does not create another account.
- A user with a barber profile retains client capabilities and can switch between the two experiences.
- Early barber profiles publish immediately after the user completes and submits the profile. There is no pre-publication identity/legal verification gate.
- Public publication does not imply identity or professional credentials have been verified.
- Client discovery location and radius are transient. Barber branch locations are explicitly confirmed and persisted.
- Barber specialties are selected from a predefined catalogue. Services, custom service creation, prices and durations are separate future functionality.
- Legal/identity checks, booking, payments, schedules, reviews and staff management are deferred.

The client-first and immediate-publication rules are recorded in merged PR #18.

## Current implementation

| Area | Status | Evidence and remaining boundaries |
|---|---|---|
| Authentication and profile recovery | Implemented | Signup, verification, sessions, durable verification/profile recovery, and authenticated client profile restoration are on main. Some worker-restart, lease-recovery and broader recovery E2E cases remain deferred. |
| Client avatar lifecycle | Implemented | Saved Cloudinary assets, replacement/removal semantics and crop metadata are integrated. The user confirmed gallery selection/save → Style DNA → Back → re-crop on Android. This is not the full cleanup-worker E2E matrix. |
| Style DNA | Implemented | The database-backed haircut inspiration catalogue is connected; semantic tags are the durable preference. Production image licensing/ownership still needs review. |
| Location resolution | Implemented | Nominatim reverse geocoding, manual search and the Android native location-permission path are integrated. iOS device behavior is still unverified. |
| Barber directory and discovery | Merged in PR #17 | `barber_profiles` is the public write-side source; a trigger projects into `user_views.barber_profile`. Discovery uses existing PostGIS locations/branch assignments and returns one barber using the nearest in-radius branch. The selected client search point remains transient. |
| Follow/unfollow | Merged in PR #17 | Follow/unfollow events and authenticated routes are integrated; followed IDs are restored through the client profile view. |
| Client onboarding completion | Merged in PR #17 | The final onboarding step routes into authenticated `clientfeed`. |
| Client Home / Profile Overview / shell | Implemented on draft PR #19 | Adds Home / Discover / Profile navigation, a limited profile overview, and an honest empty community-feed state. It introduces no demo posts or fake persistence. PR #19 remains open and unmerged. |
| Future social feed | Not implemented | The intended feed will eventually contain posts from followed barbers and publicly shared client photos. The current Home empty state is only the foundation; there are no feed APIs or publishing workflows yet. |
| Client UX polish | Deferred | The user considers the current Client Home acceptable as a functional starting point, but not professionally designed. A UX-design partner may refine it later; that does not block backend/domain work. |
| Become a Barber | Not implemented | The existing directory schema provides the foundation, but no self-onboarding, owner association workflow, barber workspace, or profile-management API exists yet. |
| iOS | Unverified | Shared Vue client code exists; iOS build, permissions, navigation and device E2E remain separate verification tasks. |

## Verification evidence

- On the discovery integration baseline, the user supplied output showing **86 server tests passed** and a successful client production build with **148 modules transformed**. This was before PR #19; it must not be treated as PR #19 verification.
- The user reported that the discovery test setup was behaving well. Exact PostGIS query outputs and the tested branch SHA were not recorded in this status snapshot.
- PR #19's current GitHub description still lists the client build, route smoke test, GPS/place confirmation check, Android E2E and French review as pending. No later PR #19 verification output has been recorded here.
- An unrelated Arcanex repository test/lint output was explicitly excluded from Barberaus status.

## Persistence boundaries

- Account credentials and the legacy barber flag are stored in PostgreSQL.
- Account and client-profile facts use CQRS events and the unified `user_views` projection.
- Client avatar bytes are stored in Cloudinary; saved asset identity and lifecycle metadata are persisted by Barberaus.
- Client haircut preferences persist semantic tag keys, not selected illustration IDs.
- Public barber records use `barber_profiles`; their public read projection is `user_views.barber_profile`.
- Barber branch locations use the existing `locations` and `barber_location_assignments` tables.
- Followed barber IDs persist in client-profile events/projections.
- Client discovery coordinates and radius remain request-time values and are not stored.

## Important technical finding before barber onboarding

The current server has two different representations of barber capability:

1. `barber_profiles.user_id` is an optional unique association between an owned public barber profile and a Barberaus account. It is the natural ownership source.
2. `user_credentials.is_barber_profile_active` is returned to the client, while the login session helper currently uses it to choose the JWT `active_profile` (`BARBER` or `CLIENT`). The account CQRS model also has `has_barber_profile` / `EnableBarberProfile`, but no current onboarding workflow ties that event to creation of a `barber_profiles` row.

Capability (“has a barber profile”) and session context (“currently using the barber workspace”) must be separated before onboarding. The recommended technical model and implementation sequence are documented in [Become a Barber](../product/specs/barber-onboarding.md). It is a proposed technical contract, not code already implemented.

## Current PR state

- PR #17: merged.
- PR #18: merged.
- PR #19: open, draft, unmerged. It is the initial Client Home/Profile shell. It remains separate from the upcoming backend/domain work and has not been marked verified here.

Do not merge a PR without explicit product-owner approval.
