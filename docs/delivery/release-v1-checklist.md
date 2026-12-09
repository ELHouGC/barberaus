# V1 Release Checklist — Client Mobile Application

**Target platforms:** Android and iOS  
**Release objective:** Client onboarding and profile management  
**Status:** Draft checklist; product decisions marked pending must be resolved before release.

## Product behavior

- [ ] Registration and required fields are approved by the product owner.
- [ ] Email verification and resend behavior are clear.
- [ ] Login, logout, and session restoration work.
- [ ] Client profile is created, retrieved, and restored.
- [ ] Avatar can be selected/captured, cropped, uploaded, and retrieved.
- [ ] Haircut preference catalog is loaded from the backend.
- [ ] Preferences can be saved and restored.
- [ ] Onboarding can be completed and revisited.
- [ ] Location behavior is explicitly decided: required, optional, or deferred.
- [ ] Minimum haircut selection rule is explicitly decided.
- [ ] Empty, loading, offline/network-error, and retry states are handled.

## Platform verification

### Android
- [ ] Release build succeeds with the documented toolchain.
- [ ] Install and launch on a supported Android device/emulator.
- [ ] Camera and gallery permissions are handled.
- [ ] Location permission and denial states are handled if location remains in scope.
- [ ] App resume, reload, and session restoration are tested.

### iOS
- [ ] Release build succeeds using macOS/Xcode and the documented Tauri iOS toolchain.
- [ ] Install and launch on a supported iOS device/simulator.
- [ ] Camera and photo-library permissions are handled.
- [ ] Location permission and denial states are handled if location remains in scope.
- [ ] App resume, reload, and session restoration are tested.

## Backend and data

- [ ] Authenticated profile read returns only the current user's data.
- [ ] Profile writes and projections are consistent.
- [ ] Session refresh and logout are tested, including cookie behavior.
- [ ] Database migrations can be applied to a clean database.
- [ ] Backup and restore procedure is documented.
- [ ] Health/readiness behavior is understood by operators.

## Quality and security

- [ ] Server test suite passes or all remaining failures are explicitly accepted with rationale.
- [ ] Client production build passes.
- [ ] The product owner has run the supported server/client verification commands locally and recorded the exact commands and results for the release evidence.
- [ ] No secrets or production credentials are committed.
- [ ] Cookie, CORS, token, and upload ownership behavior has been reviewed.
- [ ] Error responses do not expose secrets or internal implementation details.
- [ ] Dependency and configuration review is complete.

## Release operations

- [ ] Production API origin and CORS settings are configured.
- [ ] Production email sender and Cloudinary settings are configured.
- [ ] Database migration and rollback/recovery plan is documented.
- [ ] Logging and error monitoring are configured.
- [ ] Privacy policy, data retention, and account deletion requirements are decided.
- [ ] Release notes and support/contact process are prepared.

Do not mark a platform ready based only on a successful desktop/web development run. Android and iOS require their own build and device/emulator evidence.
