# Barberaus — Project Status

**Snapshot date:** 2026-12-18  
**Main baseline:** `c8b9bec825e019cfca77cdbc167580a0b46636fd`  
**Merged milestones:** [#17 — barber discovery and follows](https://github.com/ELHouGC/barberaus/pull/17), [#18 — client-first account and publication decision](https://github.com/ELHouGC/barberaus/pull/18), [#19 — Client Home](https://github.com/ELHouGC/barberaus/pull/19), [#20 — Become a Barber design](https://github.com/ELHouGC/barberaus/pull/20), [#21 — account/barber read-model split](https://github.com/ELHouGC/barberaus/pull/21)  
**Open feature PR:** [#22 — capability and workspace-context separation](https://github.com/ELHouGC/barberaus/pull/22), draft, local verification pending  
**Next mission:** Finish the initial Vue barber-onboarding flow and basic Barber workspace entry, then run the consolidated Android E2E pass.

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
| Barber directory and discovery | Merged in PR #17; refactored in PR #21 | `barber_profiles` is the normalized public source; discovery reads it directly and uses `account_views` only for followed-barber counts. Existing PostGIS branch selection remains unchanged. |
| Follow/unfollow | Merged in PR #17 | Follow/unfollow events and authenticated routes are integrated; followed IDs are restored through the client profile view. |
| Client onboarding completion | Merged in PR #17 | Final onboarding step routes into authenticated `clientfeed`. |
| Client Home / Profile Overview / shell | Merged in PR #19 | Adds Home / Discover / Profile navigation, a limited profile overview, and an honest empty community-feed state. No demo posts or fake persistence. |
| Future social feed | Not implemented | Intended future sources are followed barbers' posts and publicly shared client photos. No feed API or publishing workflow exists. |
| Client UX polish | Deferred | Current Client Home is a functional starting point, not professionally designed. Refinement is deferred until a design partner is available. |
| Become a Barber | Design merged in PR #20; B1 backend in PR #22; minimal profile API in draft PR #23 | Capability and workspace switching are implemented in code. PR #23 adds the specialty catalogue, authenticated owned-profile create/read operations and client API contracts. Initial Vue onboarding UI, profile completion, shop/branch and mobile-coverage workflows remain pending. Local verification is deferred until the onboarding flow is integrated. |
| Account/barber read-model refactor | Implemented in PR #21 | `user_views` became account-scoped `account_views`; Rust projection is `AccountView`; barber data is read from normalized `barber_profiles`. `has_barber_profile` is not stored in the account projection. |
| iOS | Unverified | Shared Vue client code exists; iOS build, permissions, navigation and device E2E remain separate verification tasks. |

## Verification evidence

- After PR #21, the user reported **87 server tests passing** and a successful client build with **157 modules transformed**. These checks predate the B1 changes in PR #22.
- PR #22 adds focused unit coverage for workspace serialization, JWT/Redis legacy-key decoding, refresh credential/account/workspace matching and account-projection handling of the legacy barber event. These tests have not yet been run locally.
- Draft PR #23 adds focused barber-profile application tests and an authenticated-route guard test. These tests have not yet been run locally.
- Per the user's instruction, the consolidated database reset, full server test run, client build and Android E2E pass will be run after the initial Vue onboarding flow is integrated. No GitHub Actions run is requested.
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

The current direct `barber_location_assignments` model does not express these relationships and needs a deliberate migration/evolution plan. See [Become a Barber](../product/specs/barber-onboarding.md) for the product model and [Read-model boundaries](../architecture/read-models.md) for the implemented `account_views` / `AccountView` boundary.

## Map picker direction

Leaflet is the recommended first candidate for the 2D branch-location picker in the Vue/Tauri WebView client. It is not installed or verified yet. The UI library, map tile provider and geocoder are separate choices: existing Nominatim handles place search/reverse geocoding, while a separately selected tile source supplies the visible basemap. Production tile hosting and its terms/attribution still need a decision. Android and iOS WebView verification is required before committing to the map dependency.

## Read-model boundary finding

PR #21 completed the targeted boundary refactor: account/client CQRS projections use `AccountView` in `account_views`, while public barber fields remain in normalized `barber_profiles` keyed by `barber_id`. Discovery and follow-target validation no longer rely on barber JSON stored in an account view.

The account view contains identity and client-profile data only. The legacy `BarberProfileEnabled` account event remains readable for event replay but is ignored by the account projection. Barber ownership is checked directly through `barber_profiles.user_id`.

## B1 capability/workspace separation

PR #22 implements B1 capability/workspace separation and the protected workspace-switch operation. Login and verification start in `CLIENT`; JWT/Redis metadata carry `active_workspace`; session responses derive `has_barber_profile` from `barber_profiles.user_id`; switching to `BARBER` checks ownership and atomically replaces session credentials. The PR remains draft. The user has chosen to defer the consolidated local/E2E verification pass until barber onboarding is integrated.

## Current PR state

- PRs #17–#21: merged.
- PR #22: open, draft; capability/workspace separation and protected workspace switching; consolidated verification deferred until onboarding integration.
- PR #23: open, draft; initial owned barber-profile API/catalogue; local verification deferred until onboarding integration.

Do not merge a PR without explicit product-owner approval.