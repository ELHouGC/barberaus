# Next Task — Review Pre-M0 Cleanup Roadmap

**Status:** Awaiting product-owner review of the audit and proposed sequence.  
**Task type:** Scope/baseline alignment; no new feature implementation yet.

## Objective

Agree on the order for closing existing gaps before M0 feature work. The immediate task is not profile restoration or Nominatim implementation: it is to confirm the repository audit and cleanup sequence.

## Source of truth

- [Server-to-client implementation audit](../audits/server-client-implementation-audit-2026-12-09.md)
- [Pre-M0 cleanup roadmap](roadmap.md)
- [Haircut catalog and preferences schema proposal](../product/specs/haircut-preferences.md)

## Proposed next engineering action after review

A0 — establish a verified baseline:
1. Reconcile PR #3's segas → sagas rename and every module reference.
2. Keep PR #2 separate; review its profile contract against the later exact-photo-ID preference requirement.
3. Reproduce the known duplicate-style projection failure.
4. Run cd server && cargo test and cd client && npm run build locally; capture exact summaries.
5. Record any existing failures without silently mixing them with fixes.

## Important scope correction

The current server and client haircut catalogs are hardcoded mockups, not a persisted catalog. Before implementing this flow, review and approve the proposed catalog tables, CQRS preference event/view changes, collection semantics, asset source, selection constraints, and replace-vs-append behavior.

## First feature after cleanup

After all pre-M0 cleanup phases are closed and verified, the first new feature is Nominatim position resolution (reverse geocoding), not barber discovery. See the roadmap for proposed boundaries and public-provider restrictions.

## Verification policy

No checks are claimed as passed until the product owner supplies exact local results or the checks are run in a suitable environment. Do not add CI workflows. Do not merge without explicit product-owner approval.
