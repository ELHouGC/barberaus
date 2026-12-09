# Next Task — V1.0: Restore the Client Profile

**Status:** Planned; begin after review/merge of the documentation-foundation PR.  
**Release:** V1 — Client onboarding and profile management  
**Task type:** Focused backend/frontend vertical slice

## Objective

Allow an authenticated client to retrieve their persisted profile and restore relevant client state after the app restarts or refreshes its session.

The current server has client-profile creation and avatar-update behavior, but the inspected API router does not register a profile retrieval endpoint. The client README also states that saved profile data/avatar are not loaded after login.

## Required discovery before implementation

1. Inspect the current user/client-profile aggregate, events, and JSONB projection.
2. Inspect the current repository/view query abstraction and schema.
3. Confirm exactly which profile fields are currently persisted and can be safely returned.
4. Inspect the client authentication bootstrap and onboarding store lifecycle.
5. Reproduce the README-reported projection test failure before deciding whether it blocks or overlaps this work.
6. Identify authorization, missing-profile, and partially initialized-profile behavior from the existing model.

Do not assume additional profile fields or change the account registration contract as part of this task.

## Scope

- Define a read response from already-persisted client-profile data.
- Add an authenticated read path through the existing transport/application/persistence boundaries.
- Add a typed client API wrapper using the existing transport conventions.
- Restore profile state after session restoration without introducing duplicate requests or overwriting unsaved onboarding drafts.
- Handle missing or not-yet-initialized profiles explicitly.
- Add backend tests for authorized and unauthorized access and relevant missing-data cases.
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

- [ ] The response contains only fields supported by the current persisted model and approved for the client.
- [ ] A client can retrieve only their own profile.
- [ ] Unauthenticated requests are rejected.
- [ ] Missing/incomplete profile state is represented deliberately, not as an unexplained server error.
- [ ] Client profile state is restored after a successful session refresh.
- [ ] Existing local onboarding drafts are not silently lost.
- [ ] Regression tests cover the read path and authorization boundaries.
- [ ] Relevant backend tests and the client build pass, or any unrelated existing failure is identified with evidence.
- [ ] API and architecture documentation are updated to match the implementation.
- [ ] A focused PR is opened; do not merge without explicit product-owner approval.

## Delivery notes

Before coding, report the verified fields and proposed response shape. If the current event/projection model cannot safely support the read path, stop and present the smallest necessary design decision instead of bypassing the established architecture.

After completion, update [project-status.md](project-status.md) and replace this file with the next single actionable task.
