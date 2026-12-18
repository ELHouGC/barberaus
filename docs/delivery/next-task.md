# Delivery Handoff — Become a Barber: Initial Owned Profile and Onboarding

**Snapshot date:** 2026-12-18  
**Repository:** `ELHouGC/barberaus`  
**Main baseline:** `c8b9bec825e019cfca77cdbc167580a0b46636fd`  
**B1 branch:** `feat/barber-workspace-context`  
**Current implementation branch:** `feat/barber-profile-creation`  
**B1 PR:** [#22 — capability and workspace-context separation](https://github.com/ELHouGC/barberaus/pull/22), draft  
**Current feature PR:** #23 — initial owned barber-profile API/catalogue, draft

## Current state

- PRs #17–#21 are merged. PR #21 completed the account/barber read-model split.
- PR #22 implements B1 capability/workspace separation and protected session switching. Its local verification is intentionally deferred.
- PR #23 adds the initial owned barber-profile API, specialty catalogue, profile read operation and client transport contracts. The initial Vue flow is still pending.
- The user reported 87 passing server tests and a successful client build (157 modules) after PR #21. Those results do **not** verify PR #22.
- The user asked to move quickly and consolidate the local database reset, full server tests, client build and Android E2E after the short Vue onboarding flow is integrated. PR #22/#23 have not yet been locally verified. No CI workflow is requested.

## Product rules to preserve

1. Every account starts in the client experience.
2. Becoming a barber adds a capability to the same account; it does not create a second account or remove client functionality.
3. Capability means ownership of a normalized barber profile; workspace means the experience currently selected for the session.
4. A manually provisioned directory profile with `user_id IS NULL` is not owned by a client account and cannot be self-claimed in this mission.
5. A user may retain both client and barber capabilities while switching workspaces.
6. Initial barber onboarding remains short: public identity, at least one predefined specialty, review and create. Shop/branch/mobile setup is progressive and separate.

## B1 first slice — implemented, not yet verified

- `barber_profiles.user_id = authenticated_user_id` is the canonical capability query. The unique constraint allows at most one owned profile per account.
- Auth responses expose `user.has_barber_profile` from that query; the value is re-resolved for refreshed sessions, not cached in Redis/JWT.
- `user_credentials.is_barber_profile_active` is removed from runtime code and dropped by `20261218160000_retire_legacy_barber_profile_active.sql`, after the earlier discovery migration has completed its one-time backfill.
- Login and successful email verification always start in `CLIENT`, even for an account that owns a barber profile.
- JWT and Redis refresh metadata use the typed `active_workspace` value (`CLIENT` / `BARBER`). Refresh rotation retains this value.
- Existing JWT claims and Redis metadata using the old `active_profile` key are still readable through serde aliases; new credentials use `active_workspace`.
- `AccountView` no longer stores `has_barber_profile`. The legacy `BarberProfileEnabled` event remains deserializable but is ignored by that projection.
- Client auth contracts/store and the profile capability card now use `has_barber_profile` and `active_workspace`.

### Local verification required

Update the local branch and reset only the disposable local development database:

```powershell
git switch feat/barber-workspace-context
git pull --ff-only
cd server
sqlx database reset
cargo test
cd ..\client
npm run build
```

Then exercise signup → email verification → login and refresh. Confirm:

- A normal account returns `has_barber_profile: false` and `active_workspace: CLIENT`.
- A profile with `barber_profiles.user_id` set to that account returns `has_barber_profile: true`, while login still returns `active_workspace: CLIENT`.
- A directory profile whose `user_id` is NULL never grants the account capability.
- Refresh keeps the workspace stored in its refresh metadata and returns a freshly resolved capability value.

The new migration requires an empty local migration run because the previous boolean column is dropped. Do not apply this reset strategy to shared or production databases.

## Implemented backend slice — owned barber-profile creation

Draft PR #23 adds the first profile-creation API. Local verification is intentionally deferred until the initial Vue onboarding flow is integrated.

- A dedicated `BarberProfileRepository` port and PostgreSQL adapter use normalized `barber_profiles`.
- `POST /api/v1/me/barber-profile` derives `user_id` only from `AuthContext`; the request contains no owner or profile ID.
- PostgreSQL generates a separate `barber_id`.
- The request requires a nonblank display name and at least one unique specialty key from the active `barber_specialties` catalogue.
- Creation explicitly publishes the profile (`is_listed = TRUE`) and leaves `rating`, `available`, image, business name and locations unset/null.
- A transaction validates active specialty keys before insert; `ON CONFLICT (user_id) DO NOTHING` enforces the one-owned-profile rule under concurrent submissions.
- Repeated creation returns the existing profile conflict. `GET /api/v1/me/barber-profile` reads only the authenticated account's owned profile.
- `GET /api/v1/catalog/barber-specialties` returns the active localized catalogue.
- Client transport contracts and API methods are in place. Vue onboarding and Barber workspace UI remain next.

Starter specialty keys seeded in this migration are `haircutting`, `fades_and_tapers`, `beard_grooming`, `hair_styling`, `hair_coloring` and `hair_design`. Treat the labels/catalogue as an initial V1 baseline for product review, not a forever-closed taxonomy.

Do not add shop, branch, mobile coverage, services, schedules, CQRS ownership events or duplicate account flags to this creation operation.

## Next implementation slice — short Vue onboarding and Barber workspace

- Add the short intro → public display name → specialty selection → review/create flow.
- Load specialty choices from the new catalogue endpoint; do not hardcode the UI options.
- After a successful create, refresh session capability and switch the session to `BARBER` using the protected workspace endpoint.
- Add a minimal Barber workspace screen with a switch-back-to-Client action. Do not build progressive shop/mobile completion in this UI slice.

### Consolidated verification checkpoint

Once initial barber onboarding is integrated, run the complete local check in one pass:

```powershell
git switch feat/barber-workspace-context
git pull --ff-only
cd server
sqlx database reset
cargo test
cd ..\client
npm run build
```

Then perform full Android E2E across signup/verification/client initialization, owned barber-profile creation, capability response, switch Client → Barber → Client, process restart/refresh in each workspace, unowned-directory profile rejection, and existing client discovery/profile behavior. The database reset is for the disposable local development DB only.

## Later mission boundaries

- Minimal barber profile creation: authenticated owner from `AuthContext`, server-generated `barber_id`, display name plus at least one standardized specialty, immediate publication after explicit submission, one profile per account.
- Progressive completion: multiple authorized shop memberships, explicit branch assignments, mobile coverage by stable commune/town identifiers, and independent discoverability readiness.
- Client and barber capabilities remain on the same account; work arrangements can be combined.
- Services, pricing, schedules, booking, payments, reviews, staff management and identity verification remain separate future features.

## Working rules

- Keep milestones narrow and inspect the source/specification before coding.
- Use production-path tests and report implemented versus verified separately.
- No GitHub Actions/minute consumption unless explicitly requested.
- No merge without explicit product-owner approval.
