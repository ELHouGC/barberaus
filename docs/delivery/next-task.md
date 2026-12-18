# Delivery Handoff — Become a Barber: B1 Ownership and Workspace Context

**Snapshot date:** 2026-12-18  
**Repository:** `ELHouGC/barberaus`  
**Main baseline:** `c8b9bec825e019cfca77cdbc167580a0b46636fd`  
**Working branch:** `feat/barber-workspace-context`  
**Current PR:** [#22 — capability and workspace-context separation](https://github.com/ELHouGC/barberaus/pull/22), draft

## Current state

- PRs #17–#21 are merged. PR #21 completed the account/barber read-model split.
- PR #22 implements the first B1 backend slice. The branch is attached to PR #22; use the current head shown on GitHub when updating your local checkout.
- The user reported 87 passing server tests and a successful client build (157 modules) after PR #21. Those results do **not** verify PR #22.
- Local database reset, server tests, client build and B1 auth E2E are still pending for PR #22. No CI workflow is requested.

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

## Next implementation slice — minimal barber-profile creation

The capability and active-workspace backend contract, including protected workspace switching, is now implemented in PR #22. The product owner has asked to move quickly and consolidate local/E2E verification after the barber onboarding flow is integrated. Do not pause for a standalone full E2E pass at this point; still keep code changes narrow and add focused tests alongside the next implementation.

Implement the first owned barber-profile creation operation:

- Add a dedicated barber profile repository port and PostgreSQL implementation; use the normalized `barber_profiles` table.
- Derive owner `user_id` exclusively from `AuthContext`; the request must not accept `user_id` or `barber_id`.
- Generate a new `barber_id` on the server.
- Require a nonblank public display name and at least one specialty from the existing canonical catalogue.
- Create the row as listed only after explicit submission; keep rating and availability NULL.
- Keep profile creation and capability resolution on the normalized `barber_profiles.user_id` ownership relation. Do not emit/use `BarberProfileEnabled` as a second ownership source.
- Enforce the existing unique ownership constraint and return a conflict when the account already owns a barber profile.
- Do not create shop, branch, mobile coverage, services or schedule records in this operation.
- Add focused repository/application/HTTP tests for missing ownership, duplicate creation, invalid specialties, generated separate `barber_id`, publication and account ownership.

After the minimal create API works, implement only the initial short Vue flow (intro, public identity, specialties, review/create) and a basic Barber workspace entry. Defer shop/mobile progressive completion until its domain model is ready.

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
