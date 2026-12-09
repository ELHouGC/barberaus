# V1 Specification — Client Mobile Onboarding

**Status:** Draft baseline derived from the confirmed V1 direction and current implementation. Product questions below remain pending.

## Goal

Deliver a complete, recoverable onboarding experience for a client using the Android or iOS application.

## In scope

1. Account registration and email verification.
2. Login and session restoration.
3. Client profile initialization and retrieval.
4. Avatar selection/capture, crop, upload, and retrieval.
5. Haircut inspiration catalog and persisted preferences.
6. Completion and re-entry behavior for onboarding.
7. Appropriate validation, loading, failure, retry, and permission states.

## Platform requirements

- Android and iOS are the V1 target platforms.
- Camera/gallery behavior must be tested on both platforms.
- Location permission behavior must be tested only if the location step remains in approved V1 scope.
- Web and desktop distribution of the client application are excluded from V1 acceptance.

## Functional expectations

### Registration and verification

- Provide clear validation and actionable errors.
- Do not activate an account before successful verification.
- Support the server's resend-verification behavior with a visible cooldown/eligibility state.
- Do not reveal sensitive account information in errors.

### Profile lifecycle

- Profile state is initialized through the established server/domain workflow.
- The client can retrieve and restore persisted data after session restoration.
- The server derives the profile owner from authenticated context, not from a client-supplied owner identifier.
- Missing or incomplete profile state is handled explicitly.

### Avatar

- Use the server-issued upload signature and existing ownership validation.
- Do not expose Cloudinary secrets to the client.
- Persist only the approved media reference and crop metadata.
- Restore the saved avatar after authentication.

### Haircut preferences

- Load the server catalog rather than relying on a disconnected local-only source.
- Validate submitted IDs on the server.
- Persist the selection and return it on profile retrieval.
- Define whether a save operation replaces or appends selections before implementation.

## Pending product decisions

- Final required registration/profile fields.
- Whether minimum age 13 remains the product policy.
- Minimum and maximum number of selected haircut styles.
- Whether location/city/radius must be collected and persisted in V1.
- Whether onboarding can be skipped or partially completed.
- Profile editability and account deletion behavior.
- Offline support expectations.

## Acceptance criteria

See [V1 release checklist](../../delivery/release-v1-checklist.md). Do not treat pending questions as resolved by current UI behavior alone.
