# Delivery Handoff — Become a Barber: B1 Ownership and Workspace Context

**Snapshot date:** 2026-12-16  
**Repository:** `ELHouGC/barberaus`  
**Main baseline:** `85ab4c3100ca41606557a15cbd3efed1f2bfa345`  
**Next product mission:** Become a Barber  
**Current implementation slice:** B1 — separate barber-profile ownership from the active session workspace. Initial barber onboarding creates a minimal profile; profile completion and work arrangements are configured progressively afterward.

## Current GitHub state

- [PR #17](https://github.com/ELHouGC/barberaus/pull/17) is merged: barber directory, PostGIS discovery, follow/unfollow and onboarding completion route.
- [PR #18](https://github.com/ELHouGC/barberaus/pull/18) is merged: client-first accounts and immediate early barber-profile publication.
- [PR #19](https://github.com/ELHouGC/barberaus/pull/19) is open and draft: initial Client Home, Discover/Profile navigation and limited Profile Overview. Professional UX refinement is deferred until a design partner is available. PR #19 has no recorded build/device verification here and must not be merged without explicit approval.
- [PR #20](https://github.com/ELHouGC/barberaus/pull/20) is open and draft: Become a Barber, progressive completion and read-model-boundary design. Documentation only; no code or schema changes.

The user supplied a successful discovery-baseline run with 86 server tests and a successful client build (148 modules) before PR #19 was opened. Do not attribute those results to PR #19. Ignore the unrelated Arcanex output.

## Product rules to preserve

1. Every account starts in the client experience.
2. Becoming a barber adds a capability to the same account; it must not create a second account or remove client functionality.
3. A client who already owns a barber profile sees “Switch to Barber Profile”; a client without one sees “Become a Barber”.
4. Initial onboarding creates and publishes a minimal barber profile after explicit submission. Work arrangements are not part of initial onboarding. Publication does not imply identity/credential verification.
5. A barber can join multiple barbershops and can also offer home visits. These arrangements can be combined and are configured after initial onboarding.
6. Initial onboarding stays short: basic public identity, specialties, review and create. Do not ask for work mode, shop affiliation, branch, mobile coverage, services or schedule in that flow.
7. After profile creation, show a freelance-marketplace-style completion percentage and actionable checklist. The score is advisory; explicit readiness rules determine discoverability and future bookability.
8. Shop work requires an authorized membership and explicit assignment to the branch(es) where the barber actually works. Membership does not imply work at every branch.
9. Creating a new shop includes adding its first exact physical branch location through a map picker; additional branches use the same flow.
10. Home-visit coverage is selected using towns/communes. The customer's precise destination is collected later for an appointment, not stored as the barber's public address.
11. GPS/map selection only positions a candidate marker; the user explicitly confirms the exact branch point before it is saved.
12. Specialties are selected from a predefined catalogue. Services, pricing and durations are a separate future feature.
13. Do not use Figma Make's React, demo data, API code, state management or persistence. Implement in the existing Vue 3 / TypeScript / Pinia / Tauri client and Rust / Axum / PostgreSQL server.

## Existing backend facts to reuse

- `barber_profiles` has a stable `barber_id`, optional unique `user_id`, public profile fields and `is_listed`.
- `barber_profiles.user_id` references `user_credentials(user_id)` and is currently unique, allowing at most one owned barber profile per account.
- A profile's public projection is keyed by `barber_id` in `user_views.barber_profile`.
- Existing PostGIS `locations` and `barber_location_assignments` attach locations directly to barber IDs and have `is_primary`.
- There is currently **no first-class barbershop entity, shop membership, shop branch or barber-to-shop-branch relationship**.
- The existing `barber_profiles.business_name` is a string, not a shop identity. Do not use it as the barbershop model.
- `UserAccountAggregate` already contains `has_barber_profile` and `EnableBarberProfile`, but no current workflow creates an owned `barber_profiles` row.
- `user_credentials.is_barber_profile_active` is returned as account state and currently determines whether `open_session()` creates a `BARBER` or `CLIENT` active-profile context.

See [Become a Barber specification](../product/specs/barber-onboarding.md) for the initial onboarding and progressive-completion model, and [read-model boundaries](../architecture/read-models.md) for the targeted projection refactor.

## B1 — Ownership and session-context separation

Before creating profiles, ensure the application distinguishes:

- **Capability:** the authenticated account owns a barber profile.
- **Active workspace:** the current session is operating in the client or barber experience.

Recommended rules:

- Treat `barber_profiles.user_id = authenticated_user_id` as the canonical ownership association.
- Keep `barber_id` distinct from `user_id`; new self-created profiles receive a new generated ID.
- Do not allow self-service claiming of old directory records where `user_id IS NULL`; this needs a separate claim/verification design.
- Login should default to `CLIENT`, even when the account has barber capability.
- Switching to `BARBER` must explicitly check ownership and update session context. Switching back to `CLIENT` must remain available.
- Do not perform a database write and a separate CQRS event and assume they are atomic. Decide how the legacy `is_barber_profile_active` and `has_barber_profile` representations remain consistent or are safely retired.

### B1 acceptance criteria

- An account with no owned profile is reported as having no barber capability.
- An account that owns a barber profile is reported as having barber capability.
- A manually provisioned profile with `user_id IS NULL` is not treated as owned by a client.
- At most one barber profile can be associated with an account.
- Login defaults to the client workspace.
- Switching to barber workspace is rejected without an owned profile and succeeds only for its owner.
- Switching back to the client workspace works without altering either profile.
- Refresh rotation preserves the active workspace; existing client-profile routes and discovery continue to work.

## B2 — Read-model boundary refactor

Before adding more barber-domain relationships:

- Rename `user_views` to `account_views`, keyed by `user_id`, containing identity and client-profile data only.
- Add barber-scoped repository/query ports against `barber_profiles` for profile reads, discovery and follow-target validation.
- Repoint discovery and follow-target validation away from `user_views.barber_profile`.
- Stop the `barber_profiles` trigger from inserting public barber data into the account view only after all consumers have moved.
- Rename `UnifiedUserView` to `AccountView` and update every projection repository to use `account_views`; do not preserve the old table/type names just for compatibility.
- Derive barber capability from `barber_profiles.user_id` for authorization, not from a cached JSON boolean.
- Add tests for accounts whose `user_id` and `barber_id` differ, projection replay, discovery and follow behavior.

Rename `20260925213950_user_view.sql` to `20260925213950_account_views.sql` and rewrite it for the new table. Reset the current development DB and apply migrations from empty; preserve existing API and feature behavior rather than preserving unimportant local rows. See [Read-model boundaries](../architecture/read-models.md) for acceptance criteria.

## B3 — Barbershop, branch and mobile coverage domain

- Finalize the shop, membership, branch and barber-branch-assignment relationships. A barber may belong to multiple shops.
- Define mobile service-area persistence using stable commune/town identifiers. Select the authoritative administrative-area dataset and import/update strategy.
- Decide the V1 join authorization mechanism. A selected public shop must not create membership without authorization.
- Define shop creation ownership and branch-management permissions.
- Model shop-based work and home visits as combinable arrangements, configured after initial barber-profile creation.
- Integrate shop branches with existing PostGIS `locations`; do not add an unrelated parallel location system.
- Define exact, explicitly confirmed map coordinates for each shop branch.
- Keep the customer's appointment destination separate from the barber's public branch locations and mobile coverage.
- Define discoverability readiness independently from profile-completion percentage.
- Define the V1 profile-completion checklist and score version after the V1 profile-field inventory. The percentage is guidance, not a publish/discovery/booking gate.

### Design decisions already confirmed

- Multiple active shop memberships per barber are supported.
- Shop work and home visits can be offered together.
- Home-visit coverage is selected by towns/communes.
- A barber can onboard with mobile coverage only, without shop affiliation.
- Work arrangements are excluded from initial onboarding and configured progressively after profile creation.
- Profile completion percentage is advisory; readiness is enforced by explicit business rules.

Still open: join authorization, shop roles/permissions, administrative-area dataset, completion checklist/weights, tile provider, and whether a newly created shop has a separate public listing/lifecycle.

## B4 — Minimal barber profile creation and publication

- Add authenticated application/API operation; derive owner identity from `AuthContext`.
- Generate a new stable `barber_id`.
- Require minimum public display identity and at least one standardized specialty.
- Create and publish the profile without requiring a shop, branch, mobile area, service or schedule.
- Preserve the client's capability; enforce one owned profile per account.
- Keep rating and availability null until real workflows exist.
- Test duplicate creation, ownership, invalid specialties and public profile projection.

## B5 — Progressive profile completion and work arrangements

- Add a profile-completion API returning percentage, scoring version, completed/pending sections and separate readiness flags.
- Add authenticated operations for shop creation, join requests/authorization, branch assignment and mobile-coverage management.
- Persist multiple authorized shop memberships, shop-owned branches, barber-branch assignments and mobile areas consistently.
- Keep a published profile out of local discovery until it has at least one valid service-arrangement path.
- Verify Leaflet in Android/iOS WebViews before adopting it for the exact branch map picker.
- Test authorization, branch constraints, location confirmation, mobile-area validation, score recalculation and readiness transitions.

## B6 — Vue progressive completion experience

The initial Become a Barber journey is deliberately short:

1. Introduction.
2. Basic public barber identity.
3. Specialties.
4. Review and create.
5. Barber workspace with profile-completion percentage and actionable checklist.

After creation, let the user complete sections independently and return later. Shop affiliation/branches and home-visit areas are separate checklist tasks; services and scheduling appear when those features ship. Do not use the percentage alone to authorize publication, discovery or bookings.

## B7 — Barber workspace and profile management

This is a separate milestone after profile creation/completion foundations. It includes profile editing, shop membership management, authorized branch management and mobile coverage editing. Services, booking, payments, scheduling, reviews and identity verification remain separate future features.


## Explicitly out of scope for this mission

- Service menu, custom services, prices, durations or branch-specific service availability.
- Booking, payments, schedules, ratings/reviews, staff management.
- Legal/identity verification or a public verification badge.
- Self-service claims of manually provisioned unowned barber profiles.
- Social feed APIs or client photo publishing (future separate mission).

## Working rules

- Inspect the exact current main/PR branch before coding.
- Keep each slice narrow and test the production path, not only helper functions.
- Report implemented versus verified separately.
- No scope expansion and no PR merge without explicit approval.
