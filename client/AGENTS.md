# Client Instructions

Applies to client/.

## Product/platform boundary

- The V1 client application targets **Android and iOS**.
- Do not treat web or desktop distribution as a V1 acceptance requirement.
- The approved B2 backend is being implemented separately from the V1 customer app. The barber/shop management experience targets desktop and mobile; its frontend integration follows B2 backend acceptance. Do not treat the current desktop Tauri shell as a V1 customer-app requirement.
- Keep platform-specific behavior isolated behind the existing Tauri plugins/composables where practical.

## Existing client conventions

- Vue 3 Composition API and TypeScript.
- Pinia for application state.
- Vue Router for navigation.
- Existing client/src/transport/ wrappers and contracts for API communication.
- vee-validate/Yup for the current form-validation approach.
- Vue I18n provides English, French and Arabic messages. Keep locale dictionaries in sync, preserve interpolation placeholders, update document `lang`/`dir`, and use logical CSS properties so components work in both LTR and RTL.

## Change rules

- Inspect existing components, stores, transport wrappers, and route guards before adding alternatives.
- Do not put secrets or provider credentials in Vite environment variables. Only public client configuration belongs in VITE_* variables.
- Do not assume browser APIs behave identically inside Android/iOS Tauri shells.
- Check permissions, cancellation, unavailable hardware, and permission-denied states for camera, gallery, and location flows.
- Keep API contracts aligned with server DTOs and documented response envelopes.
- For localized UI changes, update all three locale bundles and verify Arabic RTL, mixed-direction text, alignment and locale persistence.
- Add loading, empty, success, and error states for user-facing asynchronous workflows.
- Run npm run build from client/ when frontend code changes. Do not claim device verification unless an Android/iOS build and device or emulator flow actually ran.
