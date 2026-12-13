# Delivery Handoff — Finish Client Discovery Before Become a Barber

**Snapshot date:** 2026-12-13  
**Repository:** `ELHouGC/barberaus`  
**Base branch:** `main` at `aa9cafe660edefcc1f25e699b0d7e03f65a29bf9`  
**Working branch:** `feat/postgis-barber-discovery`  
**Implementation head covered by this handoff (before the documentation-only commit):** `eb9a8852415b9592db96272e215fd146d05d6d34`  
**Pull request:** [#17 — Implement unified barber discovery and persisted follows](https://github.com/ELHouGC/barberaus/pull/17), open, draft, not merged  
**Immediate objective:** Verify the client discovery/onboarding slice before starting the Become a Barber workflow.

## Product rules to preserve

1. Every new account starts as a client. Do not add an account-type choice to signup.
2. A client later adds barber capability from Account Settings, without creating another account or losing client capabilities.
3. In the early product phase, a completed barber profile/portfolio is published immediately when submitted. Do not add a pre-publication manual review or identity/legal gate.
4. Public listing is not identity or credential verification. Do not display a verified badge or imply checks that have not happened.
5. Legal/identity confirmation workflows are deferred for a later product phase.
6. The client's discovery location and radius are transient request inputs. Require explicit confirmation for each discovery entry; do not save them to the profile.

The first five product rules are recorded in documentation-only PR #18, which is open and not merged as of this snapshot. Do not silently treat that separate PR as merged.

## What PR #17 implements

### Public barber identity and discovery

- `barber_profiles` is the normalized write-side source for public directory profiles. A stable `barber_id` exists independently of a Barberaus login account.
- A projection trigger writes the public barber fields into the canonical `user_views.barber_profile` read model.
- The existing PostGIS `locations` table, geography column and GiST index are reused. Branch assignments reference `barber_profiles`.
- Authenticated `POST /api/v1/me/barbers/search` uses `ST_DWithin` in metres and returns each listed barber once, using the nearest in-radius branch.
- The client removes the static demo dataset. It searches only after an explicit GPS/place confirmation; free text without coordinates is not a search point.
- Missing ratings and availability remain unavailable; do not fabricate business facts.

### Follow/unfollow

- Authenticated routes:
  - `POST /api/v1/me/barbers/{barber_id}/follow`
  - `DELETE /api/v1/me/barbers/{barber_id}/follow`
- Follow uses the existing `FollowBarber` / `BarberFollowed` model. Unfollow adds `UnfollowBarber` / `BarberUnfollowed`; repeating an unfollow is an idempotent no-op.
- `GET /api/v1/me/profile` returns `followed_barber_ids`; the client restores this state and only updates UI state after API success.
- Discovery follower counts use the current unified client-profile followed-ID projections.

### Onboarding integration

- The final Continue action now replaces the onboarding route with authenticated `clientfeed`, instead of targeting the unregistered `onboarding-barbers` route.
- `ClientFeed.vue` is still a placeholder. Treat the route correction and the finished client landing experience as separate items.

## Verification plan — do this before review or merge

### 1. Establish the branch baseline

Run on the exact PR #17 head:

```powershell
cd server
cargo test

cd ../client
npm run build
```

Record the exact commit SHA, command output and any failures. Distinguish a failure introduced by PR #17 from a pre-existing baseline failure. Do not claim a check passed based on an earlier branch's output.

### 2. Verify migrations and the public-profile projection

- Apply the complete migration set to a resettable local PostgreSQL/PostGIS database. The new barber-discovery migration is `20261213000001_barber_discovery_profiles.sql`.
- Confirm the migration reuses the existing PostGIS extension, `locations` table, geography column and GiST index. Do not create a parallel location table or duplicate the extension.
- Create a profile through the documented provisioning procedure and confirm the projection trigger populates `user_views.barber_profile`.
- Verify the stable `barber_id`, listing state, profile fields, and branch assignment references.
- Do not write directly to `user_views`; do not create fake `user_credentials` rows to make a public barber discoverable.

Provisioning reference: [Manual barber directory provisioning](../operations/barber-discovery-provisioning.md).

### 3. Verify PostGIS search semantics

Use only verified profile details and verified branch coordinates for any manually provisioned directory entry.

- Confirm unlisted profiles are excluded and listed profiles with no qualifying branch do not appear.
- Test points inside, exactly on, and outside the requested radius boundary.
- Confirm distance values are in metres and use the intended WGS84 geography calculation.
- Give one barber multiple branches and verify the API returns that barber once, selecting the nearest branch that is inside the radius.
- Check specialty filters and response fields against the actual stored profile values.
- Confirm the client submits only an explicitly confirmed coordinate pair. Free-text input alone must not execute a coordinate search.
- Confirm the selected client point/radius are not written to client-profile events or `user_views`.

Do not seed fabricated people, businesses or coordinates. If no genuine verified directory data is available, keep the production directory empty and cover geometry/radius cases with isolated integration-test fixtures.

### 4. Verify follow/unfollow persistence

- Follow a real provisioned test profile and confirm the event and projection update.
- Repeat follow and verify the documented duplicate-follow response; do not create duplicate followed IDs.
- Unfollow and confirm the event/projection update.
- Repeat unfollow and confirm the idempotent no-op behavior.
- Reload the authenticated profile and confirm `followed_barber_ids` is restored.
- Verify cards/profile sheets update only after a successful API response.
- Verify follower counts come from the projection and are not hardcoded or fabricated.

### 5. Verify the Android client path

Run the full integrated path on the user's Android test device:

1. Start from a clean or signed-in client state as appropriate.
2. Complete location selection through GPS or a manually selected, geocoded place; confirm that search does not run before confirmation.
3. Verify discovery with provisioned test data, or the expected empty state when no real profiles are provisioned.
4. Follow a barber, open the profile sheet, unfollow, and confirm the UI and API remain consistent.
5. Continue from discovery and confirm navigation reaches authenticated `clientfeed`.
6. Close and reopen the app; verify the signed-in profile and followed IDs restore without reopening the one-time onboarding flow.

The saved-avatar re-crop path has already been user-tested on Android (gallery selection/save → Style DNA → Back → re-crop). A subsequent white screen after clearing app data was traced to a stale PowerShell/Vite process; it was not established as an application regression. Neither result is a substitute for this PR #17 integrated test.

iOS build, location permission behavior, and device E2E remain separate verification work.

## Known gaps and constraints

- No fake barber profiles or branch coordinates are seeded. An empty discovery result is expected until genuine data is provisioned.
- `ClientFeed.vue` is a placeholder; the final onboarding route is fixed, but the client landing experience is not finished.
- No barber self-registration/account claiming, Become a Barber UI, barber-side tools, shop management, booking, payments, ratings/review aggregation, or schedules/availability workflows are included in PR #17.
- Location persistence is deliberately out of scope and must not be reintroduced as a supposed prerequisite.
- No GitHub Actions workflow is expected; local verification is the selected approach.

## Exit criteria before starting Become a Barber

- [ ] PR #17 server tests pass on the current head, or any baseline failures are isolated and understood.
- [ ] Client production build passes on the current head.
- [ ] Clean/resettable PostGIS migration and profile-projection checks pass.
- [ ] Radius boundary, distance, nearest-branch deduplication and filtering checks pass.
- [ ] Follow, duplicate-follow, unfollow, repeated-unfollow and profile-restoration checks pass.
- [ ] Android discovery-to-clientfeed E2E passes.
- [ ] The minimal client landing gap is resolved or explicitly scoped and accepted as the next separate client task.
- [ ] PR #17 has been reviewed and explicitly approved before merge.
- [ ] PR #18 product decisions are reviewed/merged before they become the implementation contract.

## Next milestone boundary — Become a Barber

Once the client path is stable, implement barber capability as an extension of the existing client account. Reuse the stable `barber_id`, `barber_profiles`, public-profile projection and existing location/branch model established here. The future workflow should create/update the same public profile structures, not create a second account identity or parallel directory model.

In the early phase, profile submission publishes immediately. Keep publication status distinct from identity/credential verification; the latter is deferred. Do not expand this handoff into booking, shop management, payment, review, or availability workflows.
