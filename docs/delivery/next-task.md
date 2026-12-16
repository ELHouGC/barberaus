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
- [PR #20](https://github.com/ELHouGC/barberaus/pull/20) is open and draft: Become a Barber ownership and shop-affiliation design. Documentation only; no code or schema changes.

The user supplied a successful discovery-baseline run with 86 server tests and a successful client build (148 modules) before PR #19 was opened. Do not attribute those results to PR #19. Ignore the unrelated Arcanex output.

## Product rules to preserve

1. Every account starts in the client experience.
2. Becoming a barber adds a capability to the same account; it must not create a second account or remove client functionality.
3. A client who already owns a barber profile sees “Switch to Barber Profile”; a client without one sees “Become a Barber”.
4. A completed barber profile is published immediately upon explicit submission in this early product phase. Public publication does not imply identity/credential verification.
5. Barber onboarding includes a shop-affiliation decision **before work locations/branches are selected**: join an existing barbershop or create a new one.
6. Joining a shop requires authorization; selecting a public shop in the UI alone must not grant membership.
7. Work locations are confirmed branch selections. GPS/map selection only positions a candidate marker and does not prove that a business operates there.
8. Specialties are selected from a predefined catalogue. Services, pricing and durations are a separate future feature.
9. Do not use Figma Make's React, demo data, API code, state management or persistence. Implement in the existing Vue 3 / TypeScript / Pinia / Tauri client and Rust / Axum / PostgreSQL server.

## Existing backend facts to reuse

- `barber_profiles` has a stable `barber_id`, optional unique `user_id`, public profile fields and `is_listed`.
- `barber_profiles.user_id` references `user_credentials(user_id)` and is currently unique, allowing at most one owned barber profile per account.
- A profile's public projection is keyed by `barber_id` in `user_views.barber_profile`.
- Existing PostGIS `locations` and `barber_location_assignments` attach locations directly to barber IDs and have `is_primary`.
- There is currently **no first-class barbershop entity, shop membership, shop branch or barber-to-shop-branch relationship**.
- The existing `barber_profiles.business_name` is a string, not a shop identity. Do not use it as the barbershop model.
- `UserAccountAggregate` already contains `has_barber_profile` and `EnableBarberProfile`, but no current workflow creates an owned `barber_profiles` row.
- `user_credentials.is_barber_profile_active` is returned as account state and currently determines whether `open_session()` creates a `BARBER` or `CLIENT` active-profile context.

See [Become a Barber specification](../product/specs/barber-onboarding.md) for the ownership and proposed barbershop model.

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

## Next barbershop and location design decisions

Before implementing B2, settle these questions:

- **Join authorization:** invitation, join request with owner approval, or another controlled method. A user must not be able to attach themselves to a shop without authorization.
- **Independent barber path:** should the flow offer “I work independently” in addition to Join / Create? This is proposed, not confirmed.
- **Shop membership cardinality:** can a barber belong to multiple shops in V1, or only one active shop?
- **Shop roles:** who can create/edit/delete branches and who can assign barbers to branches?
- **Shop publication:** PR #18 confirms immediate barber-profile publication; whether a created shop gets its own public listing/lifecycle needs a separate decision.

The proposed conceptual data relationships are:

- Barbershop: separate public business identity with owner.
- Membership: account/barber profile ↔ shop, with role and lifecycle status.
- Shop branch: shop ↔ a canonical PostGIS location.
- Barber branch assignment: barber ↔ the specific shop branch where they work.

Do not duplicate one shop's branch addresses for every barber. Do not assume every barber member works at every branch. The existing direct `barber_location_assignments` model does not express these relationships and needs a deliberate migration/evolution plan.

## B2 — Barbershop and branch domain

After B1:

- Finalize the shop, membership, branch and barber-branch-assignment relationships.
- Decide the V1 join authorization mechanism, independent-barber path, membership cardinality and management roles.
- Define shop creation ownership and branch permissions.
- Design transaction boundaries and integration with existing `barber_profiles` and PostGIS `locations`; do not add an unrelated parallel location system.
- Add integration tests for unauthorized joins, membership state transitions, branch ownership, and transaction rollback.

## B3 — Create and publish barber profile

- Add authenticated application/API operation; derive owner identity from `AuthContext`.
- Generate a new stable `barber_id`.
- Support joining an authorized existing shop or creating a new shop.
- Validate canonical specialties, shop affiliation, and one or more confirmed authorized work branches.
- For a newly created shop, persist shop identity, branches, owner membership, barber profile and assignments consistently.
- Set `is_listed = TRUE` only after successful final submission, consistent with immediate barber-profile publication.
- Keep rating and availability null until real workflows exist.
- Test rollback/recovery, duplicate creation, ownership, join authorization, invalid coordinates/specialties, branch constraints and discovery projection.

## B4 — Vue onboarding

Build the screens in this order using our existing Vue 3 / TypeScript / Pinia / router / transport / i18n architecture:

1. Introduction.
2. Personal barber profile.
3. Specialties.
4. Barbershop affiliation: Join existing / Create new.
5. Branch/work locations: select existing shop branches or create shop branches as authorized; include GPS marker placement and explicit confirmation.
6. Preview.
7. Publish success.

The independent-barber path stays out until confirmed. Existing shop members cannot add or edit shop branches unless their role authorizes it. The profile image source is still pending; do not assume the client avatar must be reused or that an image is mandatory.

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
