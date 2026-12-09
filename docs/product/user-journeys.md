# Primary User Journeys

These journeys describe the current V1 product direction. Detailed field-level behavior must remain aligned with the approved specifications.

## Journey 1 — Create and verify an account

1. Client opens the Android or iOS app.
2. Client submits the registration form.
3. Server creates the account and initiates email verification.
4. Client enters the verification code.
5. Server verifies the code and activates the account.
6. Client proceeds to the authenticated onboarding experience.

Current implementation note: the signup API currently accepts full_name, date_of_birth, and gender alongside email/password and enforces a minimum age of 13. Whether these are the final product fields/policy requires confirmation.

## Journey 2 — Sign in and restore a session

1. Client submits credentials.
2. Server verifies credentials and returns an access token while setting the refresh credential.
3. Client keeps the access token in memory.
4. On app startup, client attempts session refresh.
5. Authenticated client can access protected screens.
6. Logout terminates the refresh session and clears local authenticated state.

## Journey 3 — Complete client onboarding

1. Client enters the avatar step.
2. Client selects an image from the gallery or captures an image with the camera.
3. Client crops/previews the image.
4. Client requests server-generated Cloudinary upload parameters.
5. Client uploads directly to Cloudinary.
6. Client submits the uploaded URL and crop metadata to the API.
7. Client chooses haircut inspiration/preferences.
8. Client completes the remaining approved onboarding steps.

The existing UI includes a location/discovery step, but its final V1 requirement and persistence behavior are pending confirmation. Current barber cards are illustrative demo data, not live discovery.

## Journey 4 — Return to the app

1. Client launches the app.
2. Client refreshes the session when possible.
3. Client retrieves the persisted profile and preferences.
4. Client sees the saved avatar/preferences and correct onboarding state.
5. Client can edit supported profile information without losing unrelated data.

Profile read/restore and preference hydration are not yet complete in the inspected repository.

## Future journeys — not V1

- Discover a barber using real location-aware results.
- View barber profiles and services.
- Follow a barber.
- Barber/shop owner manages profile, services, hours, and availability.
- Client requests an appointment; barber/shop manages its lifecycle.
