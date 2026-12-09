---
name: vue-tauri-mobile
description: Use for Barberaus Vue 3, TypeScript, Pinia, routing, API integration, Tauri 2, and Android/iOS native capability work.
---

# Vue / Tauri Mobile Workflow

## Platform boundary

The V1 client targets Android and iOS. Web or desktop behavior is not a V1 release criterion. The future barber/shop management system is intended for desktop and mobile, but its architecture is pending.

## Inspect first

Read client/AGENTS.md, then inspect the relevant view, component, store, composable, route, API wrapper/contracts, and native Tauri capability configuration.

## Implementation rules

- Follow the existing Vue 3 Composition API and TypeScript patterns.
- Keep state ownership in the appropriate Pinia store/composable.
- Reuse the shared transport and typed API wrappers.
- Keep secrets on the server.
- Handle loading, empty, error, retry, and cancellation states.
- Treat native permissions as user-controlled; handle denial and unavailable services.
- Check Android and iOS plugin/platform compatibility independently.
- Do not confuse local Pinia state or demo fixtures with server persistence.

## Verification

Run npm run build from client/. For native work, run the relevant Android/iOS build or device flow when the required toolchain is available. Report platforms not tested explicitly.
