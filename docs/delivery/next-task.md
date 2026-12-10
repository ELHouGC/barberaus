# Next Task — A0 Repository Truth and Baseline Verification

**Status:** PRs #2, #3 and #4 are merged. Local baseline results have now been captured. Nominatim runtime health and an Algeria reverse lookup are verified. PR #6 contains targeted fixes for the reproduced server projection failure and client plugin declaration issue; it remains open and unmerged pending local verification.

## Objective

Close A0 with passing server tests and client build, plus runtime verification of the merged profile-restore path. Do not begin A1 until those checks and any remaining failures are recorded.

## Source of truth

- [Complete client onboarding roadmap](roadmap.md)
- [Server-to-client implementation audit](../audits/server-client-implementation-audit-2026-12-09.md)
- [Haircut catalog and semantic preferences](../product/specs/haircut-preferences.md)
- [External integrations and native capabilities](../architecture/external-integrations.md)

## A0 work sequence

1. **Module baseline — source-checked:** main contains the renamed `application/sagas` module and `cqrs.rs` imports `EmailVerificationSaga` from it.
2. **Server test baseline — reproduced:** on the pre-fix main baseline, `cargo test` ran 41 tests: 40 passed and `domain::views::unified_user_view::tests::style_preference_projection_appends_event_styles_without_duplicates` failed because the projection appended duplicate semantic tags. PR #6 changes only the read projection's duplicate handling; the existing CQRS event and aggregate append semantics remain unchanged. Re-run the complete suite on PR #6.
3. **Client build baseline — reproduced:** `npm run build` failed with TS2307 for `tauri-plugin-location-settings-api`. The local plugin's package metadata and Rollup config expect `dist-js/index.d.ts`, while its tsconfig set `noEmit: true`. PR #6 removes that contradictory setting so the configured declaration output can be generated. Re-run the complete build and confirm the declaration file exists.
4. **Nominatim — locally verified:** Docker reports `server-nominatim-1` healthy. `curl.exe -i http://127.0.0.1:8081/status` returned HTTP 200 and `OK`. A reverse lookup using `format=geocodejson` at the supplied Algiers test coordinate returned a Feature with Algeria address fields and `country_code=dz`. This verifies the local service and data coverage for that test coordinate; Barberaus application integration is still not implemented.
5. **Profile restore:** exercise authenticated `GET /api/v1/me/profile` against local PostgreSQL, then verify hydration after startup refresh, login, email verification and account switching.
6. **Record and close:** update [project status](project-status.md) with the post-fix test/build outcomes and profile-restore evidence. Keep native Android/iOS device verification in its later roadmap phase.

## Current A0 blockers

- PR #6 must be reviewed and locally verified before merge.
- The full profile-restore path has not yet been exercised against the user's local PostgreSQL/Redis environment.
- No Android/iOS device or release-build verification is claimed.

## Product decisions already reflected in the roadmap

- The PostgreSQL haircut catalog schema is accepted.
- Haircut photos are illustrative; the existing CQRS preference event remains unchanged and stores semantic tags only.
- The existing local Nominatim service is the intended reverse-geocoding provider for onboarding.
- Real barber profile suggestions are part of onboarding completion. Initial records will be populated manually in the canonical model, preparing for later barber self-onboarding.
- Barber self-onboarding, shop management, booking and a full social feed remain future scope.

## Verification and delivery policy

No checks are claimed as passed unless their exact results are recorded. Do not add CI workflows. Do not merge a PR without explicit product-owner approval.
