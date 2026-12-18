# Barberaus — Project Status

**Snapshot date:** 2026-12-18  
**Merged milestones:** PRs #17–#21  
**Open implementation PRs:** [#22 — capability/workspace separation](https://github.com/ELHouGC/barberaus/pull/22); [#23 — initial barber profile creation/onboarding](https://github.com/ELHouGC/barberaus/pull/23), stacked on #22  
**Documentation PR:** [#24 — document later community direction and align roadmap](https://github.com/ELHouGC/barberaus/pull/24)  
**Current next milestone:** **B2 — Shops, memberships, branches, mobile coverage**  
**Later milestones:** B3 services, B4 availability/schedules, B5 booking workflow  
**Deferred:** Payments, cancellations, reviews, business analytics, and community sharing

## Current implementation

| Area | Status | Evidence / boundary |
|---|---|---|
| Authentication and recovery | Implemented on main | Signup, verification, sessions, and profile recovery are integrated. Some worker restart/lease-recovery checks remain deferred. |
| Client avatar lifecycle | Implemented on main | Cloudinary upload, replacement, crop metadata, and cleanup workflow integrated. User confirmed Android gallery save/re-crop flow. |
| Style preferences | Implemented on main | Database-backed haircut inspiration catalogue; durable preference is semantic tags. Asset licensing review remains. |
| Location resolution | Implemented on main | Nominatim reverse lookup, manual search, and Android location-permission path integrated. iOS device verification remains. |
| Barber discovery and follows | Merged in PR #17; read-model refactor in #21 | Public profile data is read from normalized `barber_profiles`; follow IDs live in the client profile projection. |
| Client Home / Profile Overview | Merged in PR #19 | Home / Discover / Profile shell and honest empty feed state. Rich social feed is not implemented. |
| Account/barber read-model separation | Merged in PR #21 | `AccountView` / `account_views` for account and client data; barber data remains normalized by `barber_id`. |
| Capability/workspace separation | Implemented in open PR #22 | Canonical ownership query, typed workspace session, protected switch endpoint. Open draft. |
| Initial barber profile/onboarding | Implemented in open PR #23 | Specialty catalogue, authenticated create/read API, short Vue onboarding, minimal Barber workspace, and switch back to Client. Open draft, stacked on #22. |
| Client feed refinement | In progress | Client avatar hydration and stale capability card fixes were pushed to PR #23. Latest changes still need the user's retest. |
| Shops, memberships, branches, mobile coverage | Not implemented; next milestone B2 | Existing direct barber-location assignments do not yet model shared shops/branches, authorization, or mobile service areas. |
| Service catalogue and barber-owned service management | Not implemented; B3 | Specialties exist; bookable service offerings do not. |
| Availability and schedules | Not implemented; B4 | No weekly schedule, exceptions, or authoritative slot-generation model. Nullable `barber_profiles.available` is not a schedule. |
| Booking workflow | Not implemented; B5 | No reservation schema, lifecycle API, or booking UX. Not the current milestone. |
| Payments, cancellations, reviews, business analytics | Later | Separate future functionality; not part of B2–B5 as currently scoped. |
| Community sharing | Deferred | Direction documented; no publishing, posts, client-photo sharing, feed, likes/comments, or moderation implemented. |

## Verification evidence

- The user reports **100 Rust tests passing** after the initial barber onboarding integration.
- The user ran Android E2E and reported two regressions: saved client avatar not showing and stale “Become a Barber” card after returning from Barber workspace.
- Three focused fixes were pushed to PR #23 (see [delivery handoff](next-task.md)). Verification of those latest commits is still pending.
- Do not attribute the 100-test result to commits pushed afterward unless the user reruns or confirms it covered them.
- No merge approval has been given for PRs #22 or #23. No CI workflow is requested.

## Current B2 domain foundation

The inspected schema currently contains:

- `barber_profiles`: public profile, separate `barber_id`, optional unique owner `user_id`, specialties and listing state.
- `locations`: canonical PostGIS point records.
- `barber_location_assignments`: direct barber-to-location relation, including a primary designation.
- `barber_specialties`: active catalogue for initial profile selection.
- `account_views`: account identity and client-profile projection.

It does not yet contain first-class shops, memberships, shop-owned branches, explicit barber-to-branch assignments, or structured mobile-service areas.

The existing `business_name` string is not a shop. Existing direct location assignments must be reviewed before replacing/evolving them; do not duplicate the physical location records.

## Intended milestone order

| Milestone | Scope |
|---|---|
| **B2** | Shops, memberships, branches, mobile coverage |
| **B3** | Service catalogue and barber-owned service management |
| **B4** | Availability and schedules |
| **B5** | Booking workflow |
| **Later** | Payments, cancellations, reviews and business analytics |

Community sharing is separately deferred. See [Community and Sharing](../product/specs/community-sharing.md).

Do not merge any PR without explicit product-owner approval.
