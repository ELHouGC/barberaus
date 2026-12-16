# Barberaus — Project Status

**Snapshot date:** 2026-12-13  
**Main baseline:** `aa9cafe660edefcc1f25e699b0d7e03f65a29bf9` (PRs #15 and #16 merged)  
**Active branch:** `feat/postgis-barber-discovery`  
**Active PR:** [#17 — Implement unified barber discovery and persisted follows](https://github.com/ELHouGC/barberaus/pull/17), open and draft; not merged  
**Next product milestone:** Finish and verify the client discovery/onboarding path before beginning the **Become a Barber** workflow.

This document separates merged implementation, user-reported device checks, code present on the open PR, and verification that is still outstanding. Code presence alone is not treated as a completed workflow.

## Product decisions

- **Client-first accounts:** Every new account starts with the client experience. A client can later add barber capability from Account Settings without creating a second account; a barber keeps client capabilities.
- **Early portfolio publication:** A completed barber profile/portfolio is published immediately when submitted. There is no pre-publication legal or identity gate in this early product phase. Public publication must not be represented as platform identity/credential verification.
- **Deferred:** Legal/identity confirmation workflows and their future effect on publication remain undecided and out of the current implementation.
- **Transient discovery location:** The client's selected GPS/place point and search radius are request-time inputs only. They are not saved to the client profile. Each entry to discovery requires a fresh explicit location confirmation.
- The first three decisions are recorded in documentation-only PR #18, which is open and not merged as of this snapshot.

## Current implementation

| Area | Current state | What is and is not verified |
|---|---|---|
| Signup, login and email verification | Connected flows are on main. Resend and durable verification/profile recovery are merged through PRs #7 and #8. | The R1–R5 branch previously passed 54 server tests and the client production build (144 modules). One injected failure after `EmailVerified` recovered on retry with the expected events and projections. Worker restart, expired-lease reclamation, concurrent claims, projection-fault replay and complete recovery E2E remain deferred. |
| Session and profile restoration | Redis-backed sessions and authenticated profile read/restore are implemented. Profile initialization is part of durable verification recovery. | Backend `GET /api/v1/me/profile` was exercised against local PostgreSQL/CQRS. Full account-switch and recovery edge-case coverage is not claimed here. |
| Avatar lifecycle | Saved Cloudinary assets, selection, replacement/removal handling, and crop metadata are implemented through PRs #9 and #11. | The user confirmed an Android gallery-select/save → Style DNA → Back → re-crop path works. This verifies the saved-image recrop path, not the full replacement/removal/cleanup-worker matrix. |
| Haircut catalog / Style DNA | The PostgreSQL-backed catalog and semantic-tag save/restore integration are merged through PR #10. | The user reached and exercised the Style DNA step on Android. A complete current-main migration/Cargo/client verification matrix is not recorded as passed. Seeded image assets still need production licensing/ownership review. |
| Location permission and lookup | Reverse geocoding, manual Nominatim search, inline confirmation UX, and the Android location-plugin serialization fix are merged through PRs #13, #15 and #16. | The user has exercised the Android location flow. A manual autocomplete query for the partial text `algie` did not return the expected completed Algiers suggestion. iOS device behavior remains unverified. |
| Barber profile source and projection | PR #17 adds normalized `barber_profiles` records and projects public profile data into `user_views.barber_profile`. | Present on the open feature branch; migration/projection behavior has not yet been locally verified for this PR head. |
| Nearby barber discovery | PR #17 adds authenticated `POST /api/v1/me/barbers/search`, using PostGIS `ST_DWithin` in metres and returning one result per barber using the nearest in-radius branch. The client removes demo records and searches only after an explicitly confirmed GPS/place point. | Present on the open feature branch. Radius boundaries, distances, nearest-branch deduplication, verified data provisioning and Android E2E are still to be checked. |
| Follow/unfollow | PR #17 adds persisted follow and unfollow events/routes, idempotent repeated unfollow, and restoration of `followed_barber_ids` through the profile API. Client state changes only after a successful API response. | Present on the open feature branch. Server tests, reload restoration and integrated UI behavior are not yet verified for this PR head. |
| Onboarding route completion | PR #17 changes the final Continue action to replace onboarding with the authenticated `clientfeed` route. | The route target is corrected in code, but the full onboarding-to-landing E2E remains outstanding. |
| Client landing | `ClientFeed.vue` is still a placeholder. | The route exists; a finished client home/feed experience does not. Do not call the client onboarding experience fully complete yet. |
| Android startup | Native Android splash and WebView bootstrap fallback are merged through PR #12; icon sizing correction is merged through PR #14. | A later white screen after clearing app data was traced by the user to a stale PowerShell/Vite process, not an application regression. This does not replace the PR #17 integrated Android E2E. |
| iOS | Shared client code exists. | Native build, permission, navigation and full device behavior have not been verified in this handoff. |

## Persistence boundaries

### Persisted by existing application paths

- Account credentials and account flags: PostgreSQL.
- Account, verification and client-profile facts: CQRS events and the `user_views` projection.
- Refresh sessions: Redis.
- Uploaded avatar bytes: Cloudinary; saved asset identity, crop metadata, selection and deletion lifecycle: `avatar_assets` plus client-profile events/projection.
- Durable haircut preference: semantic tag keys. Selected illustration card IDs remain transient.
- Barber directory data on PR #17: `barber_profiles`, branch assignments and the existing PostGIS `locations` table; the unified public profile projection is `user_views.barber_profile`.
- Followed barber IDs on PR #17: client-profile events and the `followed_barber_ids` projection.

### Intentionally not persisted

- The client's current GPS/place coordinates, resolved discovery point, or radius.
- Transient discovery filters and selected catalog illustration IDs.
- A resumable onboarding step. The intended first-run journey is one-time; after leaving it, the user proceeds to the client landing route rather than reopening an unfinished step.

## PR #17 scope and boundaries

Implemented in the branch:
- A stable `barber_id` and normalized `barber_profiles` write source, which can represent public barbers before they create Barberaus accounts.
- Projection into the canonical `user_views.barber_profile` read model.
- Reuse of existing PostGIS locations/geography/GiST infrastructure and branch assignments.
- Authenticated radius search, with a single result per barber based on the nearest matching branch.
- Explicitly confirmed, transient client search point; static demo dataset removed.
- Persisted follow/unfollow and profile restoration.
- Final onboarding Continue route corrected to authenticated `clientfeed`.

Not included:
- Barber self-registration/account claiming or the Become a Barber UI.
- Barber-side tools or shop management.
- Booking, payment, ratings/review aggregation, or schedule/availability workflows.
- Fake profiles, fake coordinates, or synthetic production directory data.

No sample barber records are seeded. Until genuine public profiles and verified branches are provisioned, an empty discovery result is expected. See [manual barber directory provisioning](../operations/barber-discovery-provisioning.md).

## Verification status

**PR #17 head has not yet had its required local verification.** Its PR description explicitly records that no `cargo test`, client production build, migration application, PostGIS integration test or device E2E has been run for that head.

Previously reported results must not be attributed to PR #17:
- R1–R5: user-reported 54/54 server tests and a successful client build (144 modules).
- The injected verification-recovery failure/retry scenario passed on that earlier branch.
- The user confirmed `cargo check` and `npm run build` on the final A2 stack.
- The user confirmed the Android saved-avatar re-crop path described above.

No GitHub Actions workflow has been added; local verification is the chosen approach. Do not merge a PR without explicit product-owner approval.

## Exit criteria before Become a Barber

1. Verify PR #17 on a resettable local PostGIS database: migration, `barber_profiles` projection, branch assignments, radius boundaries, nearest-branch selection and distances.
2. Verify follow, duplicate-follow behavior, unfollow, repeated-unfollow idempotency, and followed-ID restoration after reload.
3. Run the server tests and client production build on the exact PR head; record any pre-existing failures separately.
4. Complete an integrated Android client path through location confirmation, discovery, follow/unfollow, route completion and app restart. Keep iOS verification tracked separately.
5. Resolve the client landing gap: `ClientFeed.vue` is a placeholder, so the route fix alone is not the finished client experience.
6. Review and merge the product decisions from PR #18 before using them as the implementation contract for the next workflow.

The next milestone after those checks is the client-first **Become a Barber** capability. It should extend the existing account and stable barber-profile model rather than introducing a second account identity or a duplicate directory/location model.
