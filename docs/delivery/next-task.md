# Delivery Handoff — Become a Barber: B1 Ownership and Session Context

**Snapshot date:** 2026-12-16  
**Repository:** `ELHouGC/barberaus`  
**Main baseline:** `85ab4c3100ca41606557a15cbd3efed1f2bfa345`  
**Next product mission:** Become a Barber  
**Current implementation slice:** B1 — separate barber-profile ownership from the active session workspace.

## Current GitHub state

- [PR #17](https://github.com/ELHouGC/barberaus/pull/17) is merged: barber directory, PostGIS discovery, follow/unfollow and onboarding completion route.
- [PR #18](https://github.com/ELHouGC/barberaus/pull/18) is merged: client-first accounts and immediate early portfolio publication.
- [PR #19](https://github.com/ELHouGC/barberaus/pull/19) is open and draft: initial Client Home, Discover/Profile navigation and limited Profile Overview. The user considers it a useful starting point; professional UX refinement is deferred until a design partner is available. PR #19 has no recorded build/device verification yet and must not be merged without explicit approval.

The user supplied a successful discovery-baseline run with 86 server tests and a successful client build (148 modules) before PR #19 was opened. Do not attribute those results to PR #19. Ignore the unrelated Arcanex output.

## Product rules to preserve

1. Every account starts in the client experience.
2. Becoming a barber adds a capability to the same account; it must not create a second account or remove client functionality.
3. A client who already owns a barber profile sees “Switch to Barber Profile”; a client without one sees “Become a Barber”.
4. A completed barber profile is published immediately upon explicit submission in this early product phase.
5. Public publication is not identity/credential verification. Do not add an identity or legal gate.
6. Barber branch locations are persisted only after explicit branch confirmation. GPS positions the map marker; it does not prove a business operates at that point.
7. Specialties are selected from a predefined catalogue. Services, pricing and durations are a separate future feature.
8. Do not use Figma Make's React, demo data, API code, state management or persistence. Implement in the existing Vue 3 / TypeScript / Pinia / Tauri client and Rust / Axum / PostgreSQL server.

## Existing backend facts to reuse

- `barber_profiles` has a stable `barber_id`, optional unique `user_id`, public profile fields and `is_listed`.
- `barber_profiles.user_id` references `user_credentials(user_id)` and is currently unique, allowing at most one owned barber profile per account.
- A profile's public projection is keyed by `barber_id` in `user_views.barber_profile`.
- Existing PostGIS `locations` and `barber_location_assignments` are already used for multiple branches; assignments include `is_primary`.
- `UserAccountAggregate` already contains `has_barber_profile` and `EnableBarberProfile`, but no current workflow creates an owned `barber_profiles` row.
- `user_credentials.is_barber_profile_active` is returned as account state and currently determines whether `open_session()` creates a `BARBER` or `CLIENT` active-profile context.

See [Become a Barber specification](../product/specs/barber-onboarding.md) for the detailed model and proposed request contract.

## B1 — Ownership and session-context separation

This is the immediate next implementation slice. Before creating profiles, ensure the application can correctly distinguish:

- **Capability:** the authenticated account owns a barber profile.
- **Active workspace:** the current session is operating in the client or barber experience.

Recommended rules:

- Treat `barber_profiles.user_id = authenticated_user_id` as the canonical ownership association.
- Keep `barber_id` distinct from `user_id`; new self-created profiles receive a new generated ID.
- Do not allow self-service claiming of old directory records where `user_id IS NULL`. That needs a separate claim/verification design.
- Login should default to `CLIENT`, even when the account has barber capability.
- Switching to `BARBER` must explicitly check ownership and issue/update session context. Switching to `CLIENT` must remain available.
- Do not perform a database write and a separate CQRS event and assume they are atomic. Decide how the legacy `is_barber_profile_active` and `has_barber_profile` representations remain consistent or are safely retired.

### B1 acceptance criteria

- An account with no owned profile is reported as having no barber capability.
- An account that owns a barber profile is reported as having barber capability.
- A manually provisioned profile with `user_id IS NULL` is not treated as owned by a client.
- At most one barber profile can be associated with an account.
- Login defaults to the client workspace.
- Switching to barber workspace is rejected without an owned profile and succeeds only for its owner.
- Switching back to the client workspace works without altering either profile.
- Existing refresh/session behavior remains correct; client-profile routes and discovery continue to work.

## B2 — Create and publish profile (after B1)

- Add an authenticated submission endpoint that derives owner identity from `AuthContext`; the client does not submit `user_id` or `barber_id`.
- Generate a new stable `barber_id`.
- Validate the public profile, canonical specialties and one-or-more branch locations.
- Require exactly one primary branch.
- Insert the profile, locations and assignments within one PostgreSQL transaction.
- Set `is_listed = TRUE` only on successful final submission, consistent with immediate-publication policy.
- Keep rating and availability null until real workflows exist.
- Test rollback, duplicate creation, ownership, coordinate bounds, specialty allowlist, primary-branch rules and discovery projection.

## B3 — Vue onboarding (after the backend contract)

Build the Introduction, Public Profile, Specialties, Branch Map/Branch List, Preview and Publish Success screens in the existing app architecture. Use the existing Nominatim and native GPS integrations. A map tap or GPS read alone must not add a branch; the barber must confirm it first.

The profile image source is still pending: decide whether to reuse the client avatar, allow a separate barber image upload, or both. Do not make an image mandatory without a product decision.

## Explicitly out of scope for this mission

- Service menu, custom services, prices, durations or branch-specific service availability.
- Booking, payments, schedules, ratings/reviews, staff management.
- Legal/identity verification or a public verification badge.
- Self-service claims of manually provisioned unowned profiles.
- Social feed APIs or client photo publishing (future separate mission).

## Working rules

- Inspect the exact current main/PR branch before coding.
- Keep this milestone narrow and test the production path, not only helper functions.
- Report implemented versus verified separately.
- No scope expansion and no PR merge without explicit approval.
