# Frontend and Tauri Architecture

## Stack

- Vue 3 Composition API.
- TypeScript.
- Pinia.
- Vue Router.
- vee-validate and Yup.
- Vue I18n (English and French).
- Vite and Tailwind CSS.
- Tauri 2 native shell and plugins.

## Main source areas

- client/src/views/ — route-level screens.
- client/src/components/ — reusable UI.
- client/src/stores/ — authentication, onboarding, and client-profile state.
- client/src/composables/ — reusable stateful/platform behavior.
- client/src/transport/ — HTTP client, API wrappers, contracts, and upload transport.
- client/src/router/ — navigation and route guards.
- client/src/i18n/ — locale setup and English/French messages.
- client/src-tauri/ — native app configuration and capabilities.
- client/tauri-plugin-location-settings/ — local native location-settings plugin.

## V1 platform direction

The V1 client application targets Android and iOS. A browser build or desktop bundle is not a V1 release acceptance criterion.

The project currently contains desktop URL/configuration and a Tauri desktop development path. Treat this as existing configuration, not a confirmed client product requirement.

## Client integration conventions

- Reuse existing typed API wrappers and shared transport.
- Keep secrets on the server; client environment variables are public build-time configuration.
- Keep access tokens in the existing auth state model.
- Avoid duplicating API calls in views when a store/composable/API wrapper already owns that responsibility.
- The client-profile store hydrates persisted profile data after session refresh, login, and email verification. It coalesces concurrent requests for the same user.
- Hydration restores the persisted avatar while preserving an unsaved local avatar draft. Semantic style tags are retained separately; do not convert them back into guessed style-photo IDs.
- Handle native permissions, user denial, disabled services, and platform limitations explicitly.
- Do not mistake local onboarding state or demo cards for persisted server data.

## Build

From client/, npm run build builds the local location-settings plugin, runs vue-tsc -b, and runs Vite production build. Native Android and iOS builds require their platform toolchains and have not been verified by this documentation audit.
