# Next Task — A0 Repository Truth and Baseline

**Status:** The A0–A6 onboarding-completion roadmap and haircut catalog schema are aligned with the product owner. The documentation is in PR #4 for review; it has not been merged into main.

## Objective

Establish a truthful, reproducible engineering baseline before changing application behavior. Do not begin A1 implementation while the open PRs and current test state are unclear.

## Source of truth

- [Complete client onboarding roadmap](roadmap.md)
- [Server-to-client implementation audit](../audits/server-client-implementation-audit-2026-12-09.md)
- [Haircut catalog and semantic preferences](../product/specs/haircut-preferences.md)
- [External integrations and native capabilities](../architecture/external-integrations.md)

## A0 work sequence

1. Reconcile PR #3's segas → sagas rename and every module reference; do not merge it as-is.
2. Review PR #2 separately. Profile restore should return semantic style tags only; exact photo-card IDs are not part of the persisted preference contract.
3. Reproduce the README-reported duplicate-style projection failure and capture the complete current server test summary.
4. Run cd server && cargo test and cd client && npm run build in the developer environment. Record exact results; separate pre-existing failures from changes.
5. Check the active Nominatim Compose service health and document the developer topology/base URL. Do not start implementing its API in A0.
6. Record the final baseline and update project status before proceeding to A1.

## Product decisions already reflected in the roadmap

- The PostgreSQL haircut catalog schema is accepted.
- Haircut photos are illustrative; the existing CQRS preference event remains unchanged and stores semantic tags only.
- The existing local Nominatim service is the intended reverse-geocoding provider for onboarding.
- Real barber profile suggestions are part of onboarding completion. Initial records will be populated manually in the canonical model, preparing for later barber self-onboarding.
- Barber self-onboarding, shop management, booking and a full social feed remain future scope.

## Verification and delivery policy

No checks are claimed as passed until their exact results are recorded. Do not add CI workflows. Do not merge a PR without explicit product-owner approval.
