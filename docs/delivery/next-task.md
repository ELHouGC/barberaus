# Next Task — A0 Repository Truth and Baseline Verification

**Status:** PR #2 (profile restore) and PR #3 (module cleanup) are merged into main. PR #4 carries the audit and agreed A0–A6 roadmap and is being finalized on top of that baseline. Runtime verification remains outstanding.

## Objective

Establish a truthful, reproducible baseline on the current main after the PR reconciliation. Do not start A1 implementation until the local server/client checks and Nominatim environment baseline are recorded.

## Source of truth

- [Complete client onboarding roadmap](roadmap.md)
- [Server-to-client implementation audit](../audits/server-client-implementation-audit-2026-12-09.md)
- [Haircut catalog and semantic preferences](../product/specs/haircut-preferences.md)
- [External integrations and native capabilities](../architecture/external-integrations.md)

## A0 work sequence

1. Confirm main includes the corrected application/sagas module and cqrs.rs import from merged PR #3.
2. Reproduce the README-reported duplicate-style projection failure and capture the complete current server test summary.
3. Run cd server && cargo test and cd client && npm run build. Record exact command output and separate pre-existing failures from regressions.
4. Exercise the authenticated GET /api/v1/me/profile path and client restore after startup refresh, login, email verification, and account switching.
5. Check the existing Nominatim service with Docker Compose, verify /status, and confirm that representative coordinates resolve against the imported Algeria data. Record the actual API topology/base URL used by the developer environment.
6. Record the exact main baseline and verification results in project-status.md before proceeding to A1.

## Product decisions already reflected in the roadmap

- The PostgreSQL haircut catalog schema is accepted.
- Haircut photos are illustrative; the existing CQRS preference event remains unchanged and stores semantic tags only.
- The existing local Nominatim service is the intended reverse-geocoding provider for onboarding.
- Real barber profile suggestions are part of onboarding completion. Initial records will be populated manually in the canonical model, preparing for later barber self-onboarding.
- Barber self-onboarding, shop management, booking and a full social feed remain future scope.

## Verification and delivery policy

No checks are claimed as passed until their exact results are recorded. Do not add CI workflows. Do not merge a PR without explicit product-owner approval.
