# Delivery Handoff — Mobile Startup Loading Screen

**Current branch:** `feat/mobile-startup-loading-screen`  
**Base:** `main` at `eb655cc462021c3f16f91361e6decbaf787cb22b`  
**Current PR:** [PR #12 — Startup loading screen during session restore](https://github.com/ELHouGC/barberaus/pull/12), open as draft.  
**Current task:** Remove the blank WebView interval while the app restores the session/profile during cold startup.

## Problem and cause

`client/src/main.ts` awaits `refreshSession()` and, when authenticated, `restoreForCurrentSession()` before Vue is mounted. The initial router is also resolved before `app.mount('#app')`. Previously, `client/index.html` supplied an empty `#app` element, so Android showed a blank white screen while those startup requests completed.

## Implementation in PR #12

- Added static Barberaus loading markup inside the existing `#app` element in `client/index.html`.
- Added same-origin `client/public/boot.css` for its dark background, scissors mark, spinner and short loading message.
- Updated the page title from `client` to `Barberaus`.
- The static shell remains visible until Vue mounts, at which point Vue replaces it with the normal routed application.
- Session refresh, profile hydration, router guards, authentication, and the Tauri CSP are unchanged.
- This is the WebView's HTML boot fallback, not the native Android/iOS operating-system splash screen.

## Verification still required

Run from `client/`:

```powershell
npm run build
npm run tauri android dev
```

On Android, verify:
1. Force-stop and reopen an installation with a valid session. The Barberaus loading shell should appear immediately, then ClientFeed should replace it after session/profile restoration.
2. Launch signed out or with an expired refresh session. The same shell should appear, then the app should route to Login without becoming stuck.
3. Test a temporary API/network delay. The loading shell should remain visible rather than exposing a blank screen.

No local build or Android device verification has been reported for this branch yet. Do not merge PR #12 until it is reviewed and the local checks/device flow are confirmed.

## Repository state

- PR #8 — transactional verification recovery: merged.
- PR #9 — persisted avatar lifecycle: merged.
- PR #10 — PostgreSQL-backed haircut catalog: merged.
- PR #11 — saved-avatar cross-origin canvas recrop fix: merged; user confirmed the Android recrop flow works.
- PR #12 — startup loading shell: open as draft.

The A3 migration syntax issue was fixed in PR #10. The user subsequently exercised the Android onboarding flow through gallery selection and Style DNA. The full migration/Cargo/client test matrix is still not recorded as passed.

## Working rules

- Keep the existing one-time onboarding/session restoration behavior.
- No GitHub Actions workflows by default; local verification is preferred.
- Do not merge without explicit product-owner approval.
