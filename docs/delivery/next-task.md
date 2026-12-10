# Next Task — A0 Repository Truth and Baseline Verification

**Status:** PRs #2, #3 and #4 are merged. On the PR #6 working branch, the server suite now passes (41/41), the client production build passes after `npm install` repaired local-package linking, and Nominatim health plus an Algeria reverse lookup are verified. PR #6 retains only the semantic-style projection fix plus delivery documentation; it remains open and unmerged pending review.

## Objective

Close A0 by validating the merged profile-restore path against the user's local PostgreSQL/Redis services, then review and merge PR #6 with explicit approval. Do not begin A1 until the restore path and branch reconciliation are recorded.

## Source of truth

- [Complete client onboarding roadmap](roadmap.md)
- [Server-to-client implementation audit](../audits/server-client-implementation-audit-2026-12-09.md)
- [Haircut catalog and semantic preferences](../product/specs/haircut-preferences.md)
- [External integrations and native capabilities](../architecture/external-integrations.md)

## A0 work sequence

1. **Module baseline — source-checked:** main contains the renamed `application/sagas` module and `cqrs.rs` imports `EmailVerificationSaga` from it.
2. **Server tests — pass on PR #6 branch:** the pre-fix baseline had 40 passed and 1 failed because the unified profile projection duplicated semantic tags. After the projection fix, the user's `cargo test` run completed with 41 passed, 0 failed. The existing CQRS event and aggregate append semantics remain unchanged. Seven dead-code warnings and one unused-dependency warning remain for later cleanup/review.
3. **Client build — pass reported; final-head recheck required:** the initial `npm run build` failed with TS2307 resolving `tauri-plugin-location-settings-api`. The user reports that `npm install` repaired local-package linking and then `npm run build` completed successfully (plugin Rollup build, `vue-tsc -b`, Vite production build; 142 modules transformed). I subsequently reverted the speculative plugin tsconfig change from PR #6, restoring it to the main-branch version. Re-run `npm run build` after syncing the latest PR branch so the final PR state is verified.
4. **Nominatim — locally verified:** Docker reports `server-nominatim-1` healthy. `curl.exe -i http://127.0.0.1:8081/status` returned HTTP 200 and `OK`. A reverse lookup using `format=geocodejson` at the supplied Algiers test coordinate returned a Feature with Algeria address fields and `country_code=dz`. This verifies the local service and data coverage for that test coordinate; Barberaus application integration is still not implemented.
5. **Profile API — verified:** the user logged in against local services and called authenticated `GET /api/v1/me/profile`. It returned `success=true`, `is_initialized=true`, the persisted Cloudinary avatar URL and crop coordinates (`x=0`, `y=128`, `width=765`, `height=765`), and an empty `selected_styles` array for this account. The API/read-model path is verified. **Client hydration remains to verify:** confirm the avatar appears in the onboarding avatar screen after UI login and after a fresh app launch/session refresh. Account-switch isolation and the not-initialized response still need a focused check.
6. **Record and close:** update [project status](project-status.md) with the post-fix test/build outcomes and profile-restore evidence. Keep native Android/iOS device verification in its later roadmap phase.

## Current A0 blockers

- Re-run `npm run build` after syncing the latest PR #6 head (plugin tsconfig has been restored unchanged).
- The backend profile endpoint has passed against local PostgreSQL/CQRS. The Vue hydration path, fresh-launch refresh and account-switch isolation still need UI/runtime confirmation.
- PR #6 awaits product-owner review and explicit merge approval.
- No Android/iOS device or release-build verification is claimed.

## Product decisions already reflected in the roadmap

- The PostgreSQL haircut catalog schema is accepted.
- Haircut photos are illustrative; the existing CQRS preference event remains unchanged and stores semantic tags only.
- The existing local Nominatim service is the intended reverse-geocoding provider for onboarding.
- Real barber profile suggestions are part of onboarding completion. Initial records will be populated manually in the canonical model, preparing for later barber self-onboarding.
- Barber self-onboarding, shop management, booking and a full social feed remain future scope.

## Verification and delivery policy

No checks are claimed as passed unless their exact results are recorded. Do not add CI workflows. Do not merge a PR without explicit product-owner approval.
