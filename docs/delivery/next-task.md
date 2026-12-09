# Next Task — V1.0: Restore the Client Profile

**Status:** Implemented in PR #2; awaiting local verification and review.  
**Release:** V1 — Client onboarding and profile management  
**Task type:** Focused backend/frontend vertical slice

## Objective

Allow an authenticated client to retrieve their persisted profile and restore relevant client state after the app restarts or refreshes its session.

The server now exposes an authenticated `GET /api/v1/me/profile` read path in PR #2. The client profile store invokes it after startup session refresh, login, and email verification, then restores the saved avatar without overwriting an unsaved local avatar draft.

The response contains only `is_initialized`, optional avatar URL/crop coordinates, and semantic `selected_styles` tags. It does not include city, search radius, onboarding completion, or identity fields.

## Required discovery before implementation

1. Inspect the current user/client-profile aggregate, events, and JSONB projection.
2. Inspect the current repository/view query abstraction and schema.
3. Confirm exactly which profile fields are currently persisted and can be safely returned.
4. Inspect the client authentication bootstrap and onboarding store lifecycle.
5. The README-reported projection test was not executed in the assistant environment. Source inspection shows the projection appends event styles while the existing test expects duplicate suppression; the product owner must run the local server suite and report the result. PR #2 does not change that projection behavior.
6. Identify authorization, missing-profile, and partially initialized-profile behavior from the existing model.

Do not assume additional profile fields or change the account registration contract as part of this task.

## Scope

- [x] Define a read response from already-persisted client-profile data.
- [x] Add an authenticated read path through the existing transport/application/persistence boundaries.
- [x] Add a typed client API wrapper using the existing transport conventions.
- [x] Restore profile state after session restoration/login/verification while coalescing duplicate requests and preserving an unsaved avatar draft.
- Handle missing or not-yet-initialized profiles explicitly.
- Add backend coverage for unauthenticated route rejection, missing/uninitialized profile mapping, and response-field mapping. An authenticated database-backed integration test remains dependent on the local test environment.
- Add client tests only if a test framework is deliberately introduced in a separately scoped task; do not introduce an unrequested test stack here.

## Out of scope

- Barber discovery and search.
- Location persistence/geocoding.
- Barber/shop accounts or management.
- Appointment booking.
- New profile fields or profile-deletion policy.
- Broad authentication refactoring.
- Desktop or web release work.

## Acceptance criteria

- [x] The response contains only the verified persisted client-profile fields.
- [x] A client can retrieve only their own profile; the user ID is taken from authenticated context.
- [x] Unauthenticated requests are rejected by the existing route auth middleware (regression test added).
- [x] Missing/uninitialized profile state maps to the existing `CLIENT_PROFILE_NOT_INITIALIZED` conflict.
- [x] Client profile state is restored after successful startup session refresh, login, and email verification.
- [x] An unsaved local avatar draft is not overwritten during hydration.
- [x] Regression tests cover response mapping, missing/incomplete state mapping, and unauthenticated route rejection.
- [ ] Product owner runs `cd server && cargo test` and `cd client && npm run build` locally and reports exact results. The README-reported duplicate-style projection failure remains unverified in this session.
- [x] API and architecture documentation are updated in PR #2.
- [x] A focused PR is opened; do not merge without explicit product-owner approval.

## Delivery notes

Design limitation recorded: the projection stores semantic style tags, not original style-photo IDs, so the UI cannot reliably restore the exact selected inspiration cards. PR #2 preserves the tags separately and does not guess a reverse mapping. Persisting photo IDs would require a separate event-contract decision and is not included.

After completion, update [project-status.md](project-status.md) and replace this file with the next single actionable task.
