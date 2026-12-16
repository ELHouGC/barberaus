# Barberaus — Project Status

**Snapshot date:** 2026-12-16  
**Main baseline:** `85ab4c3100ca41606557a15cbd3efed1f2bfa345`  
**Merged milestones:** [#17 — barber discovery and follows](https://github.com/ELHouGC/barberaus/pull/17), [#18 — client-first account and publication decision](https://github.com/ELHouGC/barberaus/pull/18)  
**Open feature PR:** [#19 — initial Client Home and profile navigation](https://github.com/ELHouGC/barberaus/pull/19), draft, not merged  
**Open design PR:** [#20 — Become a Barber, progressive completion and read-model design](https://github.com/ELHouGC/barberaus/pull/20), draft, documentation only  
**Next mission:** Become a Barber — start with ownership and active-workspace separation, then shop/branch and mobile-coverage domain design.

This document distinguishes repository state, user-reported checks, and work still pending. A successful check on an earlier branch is not attributed to a later PR.

## Confirmed product decisions

- Every account starts with the client experience. Becoming a barber adds a capability to the same account; it does not create a second account or remove client capabilities.
- A barber retains client capability and can explicitly switch between Client and Barber workspaces.
- Minimal barber profiles publish immediately after the user completes and submits initial onboarding (basic public identity plus at least one specialty). Public publication does not imply identity, qualifications, or legal credentials have been verified. A published profile is not locally discoverable until it has at least one valid customer-service arrangement.
- A barber can join multiple barbershops and can also offer home visits. These arrangements can be combined; a mobile-only barber does not need shop affiliation.
- Initial barber onboarding is intentionally short and does not ask for work arrangements. Shop affiliations, branch assignments and mobile coverage are completed progressively afterward.
- The Barber workspace should show a freelance-marketplace-style profile-completion percentage and actionable checklist. The percentage is guidance; explicit readiness rules control discoverability and future booking eligibility.
- Shop membership must be authorized. The barber then selects the branch(es) where they actually work; membership does not imply working at every shop branch.
- Creating a new shop includes placing its first branch at an exact physical location using an interactive map picker. Additional branches use the same flow.
- Home-visit coverage is selected by towns/communes. The customer's exact destination is collected later for an appointment, not stored as the barber's public address.
- GPS/map selection positions a candidate marker; the user explicitly confirms a shop branch point before it is saved.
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
| Become a Barber | Not implemented | Existing barber directory foundation is reusable, but minimal self-onboarding, profile-completion progress, multiple shop memberships, shop-owned branches, mobile coverage and barber workspace are not implemented. PR #20 records the proposed design only. |
| Account/barber read-model refactor | Proposed, not implemented | Current `user_views` mixes account/client projection data with barber-profile JSON keyed by `barber_id`. The proposed refactor makes `user_views` account-scoped and reads barber data from `barber_profiles` and normalized relationships. No code/schema changes yet. |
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

The confirmed onboarding model therefore needs to support:

1. A barber joining multiple existing barbershops or creating a new one.
2. Authorization before joining an existing shop.
3. Multiple barbers and multiple physical branches per shop.
4. Explicit barber-to-branch assignments for the branches where they actually work.
5. Home visits alongside shop work, or as the only work arrangement.
6. Mobile coverage selected by towns/communes; a customer's precise appointment destination remains separate.
7. Exact map-based location confirmation for each new shop branch.

The current direct `barber_location_assignments` model does not express these relationships and needs a deliberate migration/evolution plan. See [Become a Barber](../product/specs/barber-onboarding.md) for the product model and [Read-model boundaries](../architecture/read-models.md) for the targeted `user_views` refactor.

## Map picker direction

Leaflet is the recommended first candidate for the 2D branch-location picker in the Vue/Tauri WebView client. It is not installed or verified yet. The UI library, map tile provider and geocoder are separate choices: existing Nominatim handles place search/reverse geocoding, while a separately selected tile source supplies the visible basemap. Production tile hosting and its terms/attribution still need a decision. Android and iOS WebView verification is required before committing to the map dependency.

## Read-model boundary finding

The current `user_views` table is keyed by generic `view_id` and stores a Rust `UnifiedUserView` containing identity, client and barber sections. Account/client CQRS projections use `user_id`; the barber-profile SQL trigger uses `barber_id`. When those identifiers differ, they are separate rows, so this is not a true unified account view. The confirmed target is a targeted refactor, not a CQRS rewrite: rename `user_views` to `account_views`, key it by `user_id`, rename `UnifiedUserView` to `AccountView`, and read barber data from `barber_profiles` and normalized relations. The current development DB can be recreated; existing application/API behavior must remain compatible. See [Read-model boundaries](../architecture/read-models.md).

## Critical technical finding before onboarding

The current server uses `user_credentials.is_barber_profile_active` to select the JWT `active_profile` at login. That conflates capability (owning a barber profile) with the currently active workspace. B1 must separate these concepts before creating a barber profile.

## Current PR state

- PR #17: merged.
- PR #18: merged.
- PR #19: open, draft, unmerged. Initial client shell/home; local verification is not recorded here.
- PR #20: open, draft, unmerged. Documentation-only Become a Barber design; no code/schema/API changes.

Do not merge a PR without explicit product-owner approval.
