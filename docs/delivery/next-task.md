# Delivery Handoff — Become a Barber: B1 Ownership and Workspace Context

**Snapshot date:** 2026-12-16  
**Repository:** `ELHouGC/barberaus`  
**Main baseline:** `85ab4c3100ca41606557a15cbd3efed1f2bfa345`  
**Next product mission:** Become a Barber  
**Current implementation slice:** B1 — separate barber-profile ownership from the active session workspace.

## Current GitHub state

- [PR #17](https://github.com/ELHouGC/barberaus/pull/17) is merged: barber directory, PostGIS discovery, follow/unfollow and onboarding completion route.
- [PR #18](https://github.com/ELHouGC/barberaus/pull/18) is merged: client-first accounts and immediate early barber-profile publication.
- [PR #19](https://github.com/ELHouGC/barberaus/pull/19) is open and draft: initial Client Home, Discover/Profile navigation and limited Profile Overview. Professional UX refinement is deferred until a design partner is available. PR #19 has no recorded build/device verification here and must not be merged without explicit approval.
- [PR #20](https://github.com/ELHouGC/barberaus/pull/20) is open and draft: Become a Barber ownership and work-arrangement design. Documentation only; no code or schema changes.

The user supplied a successful discovery-baseline run with 86 server tests and a successful client build (148 modules) before PR #19 was opened. Do not attribute those results to PR #19. Ignore the unrelated Arcanex output.

## Product rules to preserve

1. Every account starts in the client experience.
2. Becoming a barber adds a capability to the same account; it must not create a second account or remove client functionality.
3. A client who already owns a barber profile sees “Switch to Barber Profile”; a client without one sees “Become a Barber”.
4. A completed barber profile is published immediately upon explicit submission in this early product phase. Public publication does not imply identity/credential verification.
5. A barber can join multiple barbershops and can also offer home visits. These arrangements can be combined.
6. Replace the generic “Work locations” UX with “How do you work?”: shop-based work, home visits, or both. A mobile-only barber does not need a shop.
7. Shop work requires an authorized membership and explicit assignment to the branch(es) where the barber actually works. Membership does not imply work at every branch.
8. Creating a new shop includes adding its first exact physical branch location through a map picker; additional branches use the same flow.
9. Home-visit coverage is selected using towns/communes. The customer's precise destination is collected later for an appointment, not stored as the barber's public address.
10. GPS/map selection only positions a candidate marker; the user explicitly confirms the exact branch point before it is saved.
11. Specialties are selected from a predefined catalogue. Services, pricing and durations are a separate future feature.
12. Do not use Figma Make's React, demo data, API code, state management or persistence. Implement in the existing Vue 3 / TypeScript / Pinia / Tauri client and Rust / Axum / PostgreSQL server.

## Existing backend facts to reuse

- `barber_profiles` has a stable `barber_id`, optional unique `user_id`, public profile fields and `is_listed`.
- `barber_profiles.user_id` references `user_credentials(user_id)` and is currently unique, allowing at most one owned barber profile per account.
- A profile's public projection is keyed by `barber_id` in `user_views.barber_profile`.
- Existing PostGIS `locations` and `barber_location_assignments` attach locations directly to barber IDs and have `is_primary`.
- There is currently **no first-class barbershop entity, shop membership, shop branch or barber-to-shop-branch relationship**.
- The existing `barber_profiles.business_name` is a string, not a shop identity. Do not use it as the barbershop model.
- `UserAccountAggregate` already contains `has_barber_profile` and `EnableBarberProfile`, but no current workflow creates an owned `barber_profiles` row.
- `user_credentials.is_barber_profile_active` is returned as account state and currently determines whether `open_session()` creates a `BARBER` or `CLIENT` active-profile context.

See [Become a Barber specification](../product/specs/barber-onboarding.md) for the proposed ownership, shop, branch, map-picker and mobile-coverage model.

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

## B2 — Barbershop, branch and mobile coverage domain

After B1:

- Finalize the shop, membership, branch and barber-branch-assignment relationships. A barber may belong to multiple shops.
- Define mobile service-area persistence using stable commune/town identifiers. Select the authoritative administrative-area dataset and import/update strategy.
- Decide the V1 join authorization mechanism. A selected public shop must not create membership without authorization.
- Define shop creation ownership and branch-management permissions.
- Model shop-based work and home visits as combinable arrangements, not one exclusive employment/work-mode value.
- Integrate shop branches with existing PostGIS `locations`; do not add an unrelated parallel location system.
- Define how each shop's first branch and subsequent branches receive exact, explicitly confirmed map coordinates.
- Keep the customer's appointment destination separate from the barber's public branch locations and mobile coverage.

### Design decisions already confirmed

- Multiple active shop memberships per barber are supported.
- Shop work and home visits can be offered together.
- Home-visit coverage is selected by towns/communes.
- A barber can onboard with mobile coverage only, without shop affiliation.

Still open: join authorization, shop roles/permissions, administrative-area dataset, tile provider, and whether a newly created shop has a separate public listing/lifecycle.

## B3 — Create and publish barber profile

- Add authenticated application/API operation; derive owner identity from `AuthContext`.
- Generate a new stable `barber_id`.
- Support multiple authorized existing-shop memberships, creating a new shop, mobile coverage, or any valid combination.
- For a new shop, persist shop identity, first confirmed branch/location, owner membership, barber profile and branch assignments consistently.
- Validate canonical specialties, shop affiliation, branch assignments, mobile area IDs and the requirement for at least one configured customer-service arrangement.
- Set `is_listed = TRUE` only after successful final submission, consistent with immediate barber-profile publication.
- Keep rating and availability null until real workflows exist.
- Test rollback/recovery, duplicate creation, ownership, join authorization, invalid coordinates/specialties, branch constraints, mobile-area validation and discovery projection.

## B4 — Vue onboarding and map picker

Build the screens in our existing Vue 3 / TypeScript / Pinia / router / transport / i18n architecture:

1. Introduction.
2. Personal barber profile.
3. Specialties.
4. **How do you work?** — select at barbershops, home visits, or both.
5. Configure shop affiliations:
   - Join one or more existing shops, wait for authorization, and select the branch(es) where the barber works.
   - Or create a new shop and add its first branch using the exact map picker. Add subsequent branches the same way.
6. Configure home visits by selecting one or more towns/communes.
7. Preview.
8. Publish success.

**Map implementation direction:** Leaflet is the recommended first candidate for this 2D picker in the existing Vue/Tauri WebView stack because it is lightweight, mobile-friendly and does not make WebGL a requirement. This is a recommendation, not an installed dependency or verified Android/iOS integration. Validate it in the real Android and iOS WebViews before committing to it.

Keep the map library, tile source and geocoder as separate concerns:
- The map library renders the interactive map and marker.
- A configurable OSM-derived tile provider or self-hosted tile source supplies map imagery. Do not assume the public OSM tile server is a guaranteed production API; preserve attribution and comply with provider terms.
- Existing Nominatim integration provides place search/reverse geocoding; it does not provide map tiles.
- GPS may initialize the map position, but the user must confirm the exact branch point.
- Keep candidate positions transient until explicit confirmation and final submission.

The independent mobile path is confirmed, so it must not stay deferred. Profile image source remains pending; do not assume the client avatar must be reused or that an image is mandatory.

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
