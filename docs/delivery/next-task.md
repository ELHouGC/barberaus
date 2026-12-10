# Next Task — A0 Repository Truth and Baseline Verification

**Status:** All open PRs (#2, #3 and #4) have been reviewed and merged. Static source verification of their merged changes is complete. Runtime verification remains outstanding.

## Objective

Close A0 by obtaining reproducible server/client test and build results, verifying the existing profile-restore path against local services, and characterizing the existing Nominatim deployment. Do not begin A1 until these results and any discovered failures are recorded.

## Source of truth

- [Complete client onboarding roadmap](roadmap.md)
- [Server-to-client implementation audit](../audits/server-client-implementation-audit-2026-12-09.md)
- [Haircut catalog and semantic preferences](../product/specs/haircut-preferences.md)
- [External integrations and native capabilities](../architecture/external-integrations.md)

## A0 work sequence

1. **Module baseline — source-checked:** main contains the renamed `application/sagas` module and `cqrs.rs` imports `EmailVerificationSaga` from it. The stale `segas` reference is no longer found in the repository code search.
2. **Projection failure — statically confirmed, not reproduced:** `UnifiedUserView::update` currently appends every style string, while its unit test expects duplicate values to be suppressed. Run the test suite to confirm the actual failure and capture the complete summary.
3. **Server tests:** run `cd server && cargo test`. Record the exact output, test counts and any failures.
4. **Client build:** run `cd client && npm run build`. Record the exact output.
5. **Profile restore:** exercise authenticated `GET /api/v1/me/profile` against local PostgreSQL, and verify restoration after startup refresh, login, email verification and account switching.
6. **Nominatim:** use Docker Compose to verify service health at `/status`, then issue a representative reverse lookup and confirm the imported Algeria data covers the test location. Record the actual API topology and configured base URL.
7. Update [project status](project-status.md) with exact main commit, commands, results and remaining platform/device verification before proceeding to A1.

## Environment limitation in this review

The assistant runtime does not have the Rust toolchain or Docker CLI, and its shell cannot resolve GitHub to materialize the repository for an npm build. Therefore no Cargo tests, client build, container health check or Nominatim data-coverage result is claimed here. GitHub has no check-runs for these PR commits because no CI workflow is configured.

## Product decisions already reflected in the roadmap

- The PostgreSQL haircut catalog schema is accepted.
- Haircut photos are illustrative; the existing CQRS preference event remains unchanged and stores semantic tags only.
- The existing local Nominatim service is the intended reverse-geocoding provider for onboarding.
- Real barber profile suggestions are part of onboarding completion. Initial records will be populated manually in the canonical model, preparing for later barber self-onboarding.
- Barber self-onboarding, shop management, booking and a full social feed remain future scope.

## Verification and delivery policy

No checks are claimed as passed until their exact results are recorded. Do not add CI workflows. Do not merge a PR without explicit product-owner approval.
