# Barberaus — Project Status

**Snapshot date:** 2026-12-16  
**Main baseline:** `85ab4c3100ca41606557a15cbd3efed1f2bfa345`  
**Merged milestones:** [#17 — barber discovery and follows](https://github.com/ELHouGC/barberaus/pull/17), [#18 — client-first account and publication decision](https://github.com/ELHouGC/barberaus/pull/18)  
**Open feature PR:** [#19 — initial Client Home and profile navigation](https://github.com/ELHouGC/barberaus/pull/19), draft, not merged  
**Open design PR:** [#20 — Become a Barber ownership and shop-affiliation design](https://github.com/ELHouGC/barberaus/pull/20), draft, documentation only  
**Next mission:** Become a Barber — start with ownership and active-workspace separation, then barbershop affiliation and work branches.

This document distinguishes repository state, user-reported checks, and work still pending. A successful check on an earlier branch is not attributed to a later PR.

## Confirmed product decisions

- Every account starts with the client experience. Becoming a barber adds a capability to the same account; it does not create a second account or remove client capabilities.
- A barber retains client capability and can explicitly switch between Client and Barber workspaces.
- Early barber profiles publish immediately after the user completes and submits the profile. Public publication does not imply identity, qualifications, or legal credentials have been verified.
- The Become a Barber flow must include a choice to join an existing barbershop or create a new barbershop **before selecting work locations/branches**.
- Barber branch/work locations must be explicitly confirmed. GPS positions a candidate marker but does not prove that a business operates there.
- Specialties use a predefined catalogue. Services, custom service creation, prices, durations and branch-specific service availability are separate future functionality.
- Client discovery location and radius are transient and are not persisted.

## Current implementation

| Area | Status | Evidence and remaining boundaries |
|---|---|---|
| Authentication and profile recovery | Implemented | Signup, verification, sessions, durable verification/profile recovery, and authenticated client profile restoration are on main. Some worker-restart, lease-recovery and broader recovery E2E cases remain deferred. |
| Client avatar lifecycle | Implemented | Saved Cloudinary assets, replacement/removal semantics and crop metadata are integrated. The user confirmed gallery selection/save → Style DNA → Back → re-crop on Android. This is not the full cleanup-worker E2E matrix. |
| Style DNA | Implemented | Database-backed haircut inspiration catalogue is connected; semantic tags are the durable preference. Production image licensing/ownership still needs review. |
| Location resolution | Implemented | Nominatim reverse geocoding, manual search and Android native location-permission path are integrated. iOS device behavior remains unverified. |
| Barber directory and discovery | Merged in PR #17 | `barber_profiles` is the public write-side source; a trigger projects into `user_views.barber_profile`. Discovery uses existing PostGIS locations/branch assignments and returns one barber using the nearest in-radius branch. Client search point remains transient. |
| Follow/unfollow | Merged in PR #17 | Follow/unfollow events and authenticated routes are integrated; followed IDs are restored through the client profile view. |
| Client onboarding completion | Merged in PR #17 | Final onboarding step routes into authenticated `clientfeed`. |
| Client Home / Profile Overview / shell | Implemented on draft PR #19 | Adds Home / Discover / Profile navigation, a limited profile overview, and an honest empty community-feed state. It introduces no demo posts or fake persistence. PR #19 remains open and unmerged. |
| Future social feed | Not implemented | Intended future sources are followed barbers' posts and publicly shared client photos. No feed API or publishing workflow exists. |
| Client UX polish | Deferred | Current Client Home is a functional starting point, not professionally designed. Refinement is deferred until a design partner is available. |
| Become a Barber | Not implemented | Existing barber directory foundation is reusable, but self-onboarding, shop affiliation, barber-owned branch/work assignments and barber workspace are not implemented. PR #20 records the proposed design only. |
| iOS | Unverified | Shared Vue client code exists; iOS build, permissions, navigation and device E2E remain separate verification tasks. |

## Verification evidence

- The user supplied a successful discovery-baseline run with **86 server tests passing** and a successful client build with **148 modules transformed**. This output predates PR #19 and must not be attributed to PR #19.
- The user reported that the discovery testing setup was behaving well. Exact PostGIS query outputs and the tested branch SHA were not recorded in this snapshot.
- PR #19's GitHub description still lists client build, route smoke test, GPS/place confirmation, Android E2E and French review as pending.
- An unrelated Arcanex repository test/lint output was explicitly excluded from Barberaus status.

## Existing barber implementation and the barbershop gap

The merged directory schema has:

- `barber_profiles`: stable `barber_id`, optional unique owner `user_id`, public barber fields, `business_name`, specialties and listing state.
- `barber_location_assignments`: direct association between a barber profile and a PostGIS `locations` record, including primary designation.

It does **not** yet have a first-class barbershop/business entity, shop membership, shop-owned branch model, or assignment linking a barber to the branch where they work. The existing `business_name` is only a string; it is not a shared shop identity.

The new onboarding requirement changes the conceptual model:

1. A barber chooses to join an existing barbershop or create a new one.
2. Shop membership must be authorized; selecting a shop is not enough to grant membership.
3. A shop can have multiple physical branches and multiple barbers.
4. A barber must select the branch(es) where they actually work; membership in a shop does not imply working at every branch.
5. Creating/editing shop branches must be permission-controlled.
6. GPS/map selection positions a candidate marker; the user explicitly confirms before the location is added.

The detailed proposed relationship model and open decisions are in [Become a Barber](../product/specs/barber-onboarding.md). In particular, join authorization, one-versus-multiple shop membership, the independent-barber option, shop roles and the separate shop-publication lifecycle still need product/technical decisions.

## Critical technical finding before onboarding

The current server uses `user_credentials.is_barber_profile_active` to select the JWT `active_profile` at login. That conflates capability (owning a barber profile) with the currently active workspace. B1 must separate these concepts before creating a barber profile.

## Current PR state

- PR #17: merged.
- PR #18: merged.
- PR #19: open, draft, unmerged. Initial client shell/home; local verification is not recorded here.
- PR #20: open, draft, unmerged. Documentation-only Become a Barber design; no code/schema/API changes.

Do not merge a PR without explicit product-owner approval.
