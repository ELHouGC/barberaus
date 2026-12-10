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
3. **Client build — verified on the latest PR #6 head:** after `npm install` repaired local-package linking, the user reran `npm run build`. The location-settings plugin Rollup build succeeded and Vite 8.3.5 transformed 142 modules and completed the production build. This run is the final-head recheck after restoring the plugin tsconfig to its original `noEmit: true` setting.
4. **Nominatim — locally verified:** Docker reports `server-nominatim-1` healthy. `curl.exe -i http://127.0.0.1:8081/status` returned HTTP 200 and `OK`. A reverse lookup using `format=geocodejson` at the supplied Algiers test coordinate returned a Feature with Algeria address fields and `country_code=dz`. This verifies the local service and data coverage for that test coordinate; Barberaus application integration is still not implemented.
5. **Profile API and initialization — verified:** authenticated `GET /api/v1/me/profile` returned `success=true`, `is_initialized=true`, the persisted Cloudinary avatar URL and crop coordinates (`x=0`, `y=128`, `width=765`, `height=765`), and an empty `selected_styles` array for this account. Source inspection confirms that the email-verification saga issues `InitializeProfile`, which sets `is_initialized=true` before onboarding begins. Therefore completion, skip or closing/reopening do not need to initialize the profile again. `onboarding_completed` is a separate field; it defaults to `false` and is not currently updated by a command/event or exposed by this profile response. `main.ts` refreshes the session and restores the profile store before mounting; login and verification also invoke profile restoration. The one-time non-resumable rule means a later launch goes to home, not back to onboarding. Do not treat generic account-switch isolation or a missing-profile API response as A0 acceptance blockers.
6. **Record and close:** update [project status](project-status.md) with the post-fix test/build outcomes and profile-restore evidence. Keep native Android/iOS device verification in its later roadmap phase.

## Current A0 status

- Server tests and the latest-head client production build have passed; local Nominatim and the authenticated initialized-profile read have been verified.
- PR #6 is ready for product-owner review and explicit merge approval. No merge has been made.
- Android/iOS device or release-build verification remains part of the later native/release phase, not an A0 blocker.

## Product decisions already reflected in the roadmap

- The PostgreSQL haircut catalog schema is accepted.
- Haircut photos are illustrative; the existing CQRS preference event remains unchanged and stores semantic tags only.
- The existing local Nominatim service is the intended reverse-geocoding provider for onboarding.
- Real barber profile suggestions are part of onboarding completion. Initial records will be populated manually in the canonical model, preparing for later barber self-onboarding.
- Barber self-onboarding, shop management, booking and a full social feed remain future scope.

## Verification and delivery policy

No checks are claimed as passed unless their exact results are recorded. Do not add CI workflows. Do not merge a PR without explicit product-owner approval.
