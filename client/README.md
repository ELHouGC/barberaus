# Barberaus Client

The Vue 3 application for Barberaus, packaged with Tauri 2 for Android and iOS. It covers authentication, client onboarding, persisted profile/preferences, location-based barber discovery, follows and the client home/profile experience.

> **Status:** The customer app includes authentication, profile restoration, style preferences, location-based discovery, follow/unfollow, and English/French/Arabic localization with RTL support. The B2 shop-management backend is being developed separately in [PR #25](https://github.com/ELHouGC/barberaus/pull/25); its management UI is part of the later B2 frontend integration pass.

## Contents

- [Current status](#current-status)
- [Quick start](#quick-start)
- [Configuration](#configuration)
- [Technology stack](#technology-stack)
- [Architecture](#architecture)
- [Key design points](#key-design-points)
- [User workflows](#user-workflows)
- [API integration](#api-integration)
- [Media and native integrations](#media-and-native-integrations)
- [Testing](#testing)
- [Known limitations](#known-limitations)

## Current status

| Capability | Status | Details |
|---|---|---|
| Signup, email verification, login | Integrated | Calls the Rust API. The client does not persist passwords or verification codes. |
| Session handling | Integrated | In-memory access token, refresh on startup and single-flight refresh on 401 with one retry. |
| Avatar upload | Integrated | Signed Cloudinary upload, persisted crop metadata, avatar restoration and saved-asset lifecycle. |
| Haircut-style preferences | Integrated | Database-backed inspiration catalogue; selected examples resolve to persisted semantic style tags. |
| Location | Integrated, transient | GPS reverse lookup and manual Nominatim place search require explicit confirmation. Search location is not persisted to the client profile. |
| Barber discovery | Integrated | Confirmed point/radius are sent to the API. The B2 backend extends eligibility to shop branches and selected mobile-service areas. Results require eligible listed barber profiles and work arrangements. |
| Follow/unfollow | Integrated | Cards and profile sheet use durable follow/unfollow endpoints and restore followed IDs from the client profile projection. |
| Onboarding completion | Integrated | The final location step routes to the authenticated client home after the one-time onboarding flow. |
| Client Home and Profile Overview | Implemented on `main` | Authenticated Home / Discover / Profile navigation, persisted-profile overview, empty feed state and conditional barber-capability entry point. Social publishing remains future work. |
| Arabic and RTL localization | Implemented on `main` | English, French and Arabic; locale persistence, document language/direction synchronization and RTL-aware layout. |
| Barber profile capability | Initial workflow implemented | Account-owned barber profile creation and workspace entry exist. B2 shop/branch management screens remain part of the later frontend integration pass. |

## Quick start

Run everything from `client/`. The API must be running first (see the [server README](../server/README.md)).

```sh
npm install
npm run dev          # builds the local location-settings plugin, then starts Vite on port 5173
```

| Command | What it does |
|---|---|
| `npm run build` | Builds the local plugin, runs `vue-tsc -b`, then `vite build`. |
| `npm run tauri dev` | Starts the Tauri desktop development shell for local development only; desktop is not a V1 customer-app distribution target. |
| `npm run tauri android dev` | Android development app. Needs the Android SDK. |

iOS development needs macOS and Xcode. The developer has reported a successful end-to-end application test; record the exact platform/device for each subsequent verification and do not infer iOS coverage from an Android run. Tauri's configured bundle targets do not guarantee that every native plugin supports every platform.

## Configuration

| Variable | Purpose |
|---|---|
| `VITE_API_BASE_URL` | API base URL. Overrides the built-in defaults. |

If it is unset, `src/transport/http.ts` picks a desktop-local development URL, a fixed development-network URL for Android, or a placeholder production URL. Always set `VITE_API_BASE_URL` for anything beyond local development.

There is no checked-in `.env.example` for the client. Do not put Cloudinary secrets in the client. The server generates the upload signature.

## Technology stack

| Responsibility | Technologies |
|---|---|
| UI | Vue 3 single-file components with `<script setup>` |
| Language and checks | TypeScript 6, `vue-tsc` |
| State and navigation | Pinia 4, Vue Router 4 |
| Forms and validation | vee-validate 4, Yup |
| Localization | Vue I18n 11 (English, French, Arabic; RTL/LTR direction switching) |
| Styling | Tailwind CSS 4 through `@tailwindcss/vite`, plus project CSS |
| Build | Vite 8 and the Vue Vite plugin |
| Native shell | Tauri 2 |
| Native features | Dialog, filesystem, HTTP, camera, mobile geolocation, and a local location-settings plugin |
| Media | Direct signed uploads to Cloudinary |

Axios is in `package.json` but is not used. The transport is Fetch in the browser and Tauri's HTTP plugin in the native shell.

## Architecture

```text
src/
├── main.ts          # Creates the app and Pinia, tries a session refresh, then mounts
├── router/          # Guest-only auth routes, authenticated client routes, onboarding steps
├── views/auth/      # Signup, login, email verification
├── views/client/    # Client Home, Profile Overview, discovery and onboarding screens
├── components/      # Shared auth, layout, avatar, and discovery UI
├── composables/     # Avatar upload, camera and gallery, device location, API error mapping, discovery filters
├── stores/          # auth.ts, onboarding.store.ts
├── transport/       # HTTP client, API wrappers, contracts, Cloudinary upload
└── i18n/            # English, French and Arabic message bundles
```

**Stores**
- `auth.ts` holds the in-memory access token and user payload, and the login, verification, refresh, and logout actions.
- `onboarding.store.ts` holds avatar/style drafts and transient onboarding values. Barber discovery keeps the confirmed search point in the active view and clears it whenever the discovery screen is entered; the point is not synced to the profile API.

**Routing.** The guard checks whether the auth store has an access token. It does not fetch a profile or enforce onboarding completion.

**Localization.** The locale comes from a saved `localStorage` preference or the browser language, with English as the fallback. Auth and API error messages use translation keys.

## Key design points

| Decision | Reason | Trade-off |
|---|---|---|
| Access token in memory only | Not readable from persistent storage. | The session is lost on reload, so the app must refresh on startup. |
| HttpOnly refresh cookie, `credentials` enabled | The refresh token is not reachable from JavaScript. | Needs CORS and cookie settings to match the server. |
| Single-flight refresh on non-auth 401, one retry | Concurrent callers share one refresh request, which avoids refresh storms. | Auth endpoints are excluded from the retry path. |
| Typed `ApiResponse<T>` instead of thrown HTTP errors | Views and stores branch on the result. Network, invalid-response, and server problem errors are normalized. | Every call site must handle the failure branch. |
| Crop coordinates sent as metadata | The original image is uploaded once. No server-side image processing. | Rendering the crop is the consumer's job. |
| Direct upload to Cloudinary with a server-issued signature | No secrets in the client. Image bytes bypass the API. | Depends on server-side URL and owner validation. |

## User workflows

### Signup, verification, and login

Signup validates the form with Yup and vee-validate and calls `POST /auth/signup`. The user is redirected to a six-digit verification form that calls `POST /auth/verify-email`. On success, a session opens and the user goes to onboarding. Login calls `POST /auth/login`. If the server reports an unverified account, the client can route the user to verification.

The server owns password hashing, code verification, account activation, and session creation.

### Session handling

On startup the client calls `POST /auth/session/refresh`. Requests send credentials and attach the access token as a bearer token. On a 401 from a non-auth endpoint, the client shares one refresh request across concurrent callers and retries the original request once. Logout calls `POST /auth/session/logout` and clears local session state whether or not the request succeeds.

### Avatar onboarding

1. The user picks a gallery image or captures a photo with the native camera.
2. The cropper supports dragging and zooming and computes crop coordinates in the source image's coordinate space. It also creates a local preview.
3. On continue, the client requests a signature from `GET /client/avatar/signature`.
4. It uploads the original image directly to Cloudinary.
5. It submits the secure URL and crop coordinates to `POST /client/avatar`.
6. The server validates the URL structure and folder ownership before saving.

### Haircut-style preferences

The style screen loads the database-backed inspiration catalogue through `GET /style-photos`. Selected photo IDs are sent through `PUT /me/style-preferences`; the backend resolves them to semantic tags for persistence. Profile restoration returns those semantic tags rather than the original illustration IDs.

### Location and discovery

The discovery screen asks the user to select an area each time it is entered. GPS coordinates are reverse-resolved through the Barberaus API, or a typed place can be selected from Nominatim suggestions. A geocoded area is not active until the user confirms it. Free-text-only areas remain unverified and do not trigger barber search. The current point is sent with the selected radius to the authenticated PostGIS search API and is not saved to the client profile.

The demo barber dataset is removed. Cards and profile sheets display public profile data and server-computed distance. Follow/unfollow controls call durable APIs and update local state only after a successful response. Follower count is derived from persisted client followed-ID projections. Ratings and availability remain nullable and are shown as unavailable until verified values exist; schedules and prices remain out of scope. The screen has distinct unselected, loading, empty, error, and results states.

## API integration

`src/transport/http.ts` is the shared client. It serializes JSON, attaches the bearer token, enables cookie transport, parses the server's success envelope, and normalizes errors.

| Wrapper | Routes called |
|---|---|
| `auth.api.ts` | Signup, resend-verification, verify-email, login, session refresh, session logout |
| `profile.api.ts` | Profile restore, avatar signature/save, style preference save, follow and unfollow actions |
| `barber-discovery.api.ts` | Authenticated nearby-barber search using a confirmed point and radius |
| `location.api.ts` | Authenticated Nominatim reverse lookup and text search |
| `cloudinary.api.ts` | Direct multipart upload to Cloudinary using the server signature |

Successful responses use `{ "success": true, "data": ... }`. Failures use problem details with a status, code, localization key, and optional field violations. Logout is a current exception and returns a JSON string.

The style-preference API is used by onboarding. A legacy WebSocket transport prototype with a fixed URL remains unused and is not part of any route or workflow.

## Media and native integrations

**Camera and gallery.** Gallery selection uses the Tauri dialog and filesystem plugins. Camera capture uses `tauri-plugin-camera-kessdev`. The captured image can arrive as a blob, a data URL, or a temporary file path, and the client converts it to a `File` before the shared validate, crop, and upload steps.

The client validator accepts JPEG, PNG, and WebP up to 5 MB. This is a usability check. It does not replace Cloudinary's handling or the server's URL and ownership validation.

**Location.** `@tauri-apps/plugin-geolocation` is registered for mobile and exposed through mobile capability permissions. The location composable checks and requests permission and reads coordinates. The local `tauri-plugin-location-settings` plugin opens the system location settings on Android and the app's settings page on iOS. Neither enables location automatically. Desktop geolocation behavior is not established by the current plugin registration.

**Tauri configuration.** `src-tauri/tauri.conf.json` sets the bundle, development URL, build commands, and content security policy. `src-tauri/capabilities/` lists the default-window plugin permissions and a mobile geolocation capability. Source configuration alone does not show that a platform build or device flow works.

## Testing

`package.json` defines no test, lint, or standalone type-check script. `npm run build` includes `vue-tsc -b`, so it is the only automated check available. There is no frontend test suite.

## Known limitations

| Area | Limitation | Possible fix |
|---|---|---|
| Onboarding flow | Integrated | The final discovery step routes to the authenticated client home after the one-time onboarding flow. |
| Style preferences | Integrated | The onboarding catalog and preference save flow are connected to the backend; the profile restores semantic tags rather than card IDs. |
| Barber discovery | Integrated | Confirmed point/radius are sent to PostGIS; profile data is read from the unified view. Real results require provisioned public barber profiles and branch positions. The selected client location remains transient. |
| Follow/unfollow | Integrated | Cards and profile sheet call durable follow/unfollow endpoints and restore followed IDs from the client profile projection. Unfollow is idempotent. |
| Profile restore | Integrated | The authenticated profile API restores the saved avatar, semantic style tags and followed barber IDs into the client stores. |
| Resend verification | The wrapper exists, but there is no UI control. | Add a control with a cooldown. |
| Route guard | Checks only that a token exists. | Check onboarding state after profile restore. |
| Tooling | No lint, test, or type-check script. Unused Axios dependency and WebSocket prototype. | Add a `typecheck` script, then remove dead code. |
| Configuration | No client `.env.example`. | Add one. |
| Features | Social feed content and client photo publishing are not implemented. Shop/branch management backend workflows are in B2 PR #25, but their client-facing management UI is pending the B2 frontend integration pass. Booking follows B3 services and B4 availability. | Separate approved milestones. |
