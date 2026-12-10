# Barberaus — Project Status

**Snapshot date:** 2026-12-10  
**Inspected application baseline:** main at eb8099e7692f328d002b37ae44fcf59c85b42a67 (PR #2 and #3 merged); documentation reconciliation merged at cf095c315230fbbb468b4ecb9aeeab40a47acbda  
**Current release focus:** V1 — Client onboarding and profile management  
**Overall status:** Early-stage; implementation is fragmented. The agreed objective is to finish the complete V1 client onboarding journey before expanding into barber/shop workflows.

> This status is based on source inspection, not runtime verification. No Cargo tests, npm build, PostgreSQL migration, Redis integration test, Android build, iOS build, or physical-device test was run as part of this audit.

## Product/platform decisions

- **Confirmed:** V1 is the client application for Android and iOS only.
- **Confirmed:** A future barber/shop management system is intended to support desktop and mobile.
- **Not decided:** The future management system's exact app boundaries, user roles, shared UI strategy, and desktop/native implementation.
- **Not a V1 requirement:** Web or desktop distribution of the client application.
- **Confirmed onboarding scope:** Real barber profile suggestions are part of V1 client onboarding. Initial barber profiles will be populated manually through controlled data operations.
- **Not in this onboarding scope:** Barber self-onboarding, shop management, booking, notifications, or payments.

## Current implementation snapshot

The table distinguishes source code presence, active client integration, and durable storage. A route/component is not considered a completed workflow merely because it exists.

| Capability | Observed state | Persistence/integration notes |
|---|---|---|
| Signup and login | Real connected happy paths | Credentials and account state persist across PostgreSQL and CQRS, but failure recovery is incomplete. |
| Email verification | Connected but incomplete | Code/hash state is in PostgreSQL; event-store activation and profile initialization can get out of sync; client resend UX is absent. |
| Session refresh/logout | Real Redis-backed flow | Client calls refresh on startup and after eligible 401s; refresh rotation is not atomic and cookie parity/security need work. |
| Client profile creation | Partial | Verification saga initializes profile; saga failure has no durable retry/reconciliation. |
| Profile read/restore | Implemented in merged PR #2; runtime verification pending | Authenticated profile endpoint and client hydration after startup refresh/login/verification; semantic style tags and saved avatar are restored. |
| Avatar first upload | Connected write path | Signed Cloudinary upload plus URL/crop metadata in CQRS/view; no complete read/replace/remove/retry lifecycle on main. |
| Haircut catalog | Mockup on both sides | Rust constants and a separate Vue hardcoded list; catalog schema is accepted but not implemented. |
| Haircut preference save | Backend prototype only | API resolves illustrative photo IDs to semantic tags; active client does not call it. Existing CQRS event persists semantic tags only and must remain unchanged. |
| Haircut preference restore | Partial | Semantic tags are the durable preference; exact selected illustration IDs are intentionally not restored. Client hydration remains to be connected. |
| Location permission/GPS | Native code present; app-level flow partial | Client obtains coordinates but holds them in in-memory state; no reverse-geocoding or durable profile write. |
| Nominatim | Local service configured; app integration missing | server/docker-compose.yml defines mediagis/nominatim:5.3, host binding 127.0.0.1:8081, persistent data volume and /status health check. No Barberaus adapter, API route or client integration yet. |
| Barber suggestions | Demo UI only today; real profiles are in agreed onboarding scope | Four static demo records currently drive the screen. Initial real profiles will be manually provisioned in the canonical model; no barber self-onboarding now. |
| Follow persistence | Missing from active workflow | Local demo IDs only; server command exists but no registered HTTP route or functioning barber-profile initialization path. |
| Onboarding completion | Broken | Active route progression contains an unregistered destination and no durable completion command/event. |
| Client landing/home | Placeholder | ClientFeed.vue contains placeholder content, no persisted profile/feed integration. |
| Native Android/iOS | Integration code present | Camera, gallery, location and settings plugin behavior has not been verified on target devices. |

## Actual persistence inventory

### Persisted through currently existing paths

- Email, password hash, full name and account flags: PostgreSQL user_credentials.
- Account identity, verification and profile-enabled facts: user-account CQRS events and user_views JSONB projection.
- Verification hashes, expiry and use state: PostgreSQL email_verifications.
- Refresh sessions: Redis, with seven-day TTL.
- Uploaded avatar bytes: Cloudinary.
- Avatar URL/crop metadata: client-profile events and user_views projection.
- Semantic haircut tags: client-profile events and user_views only when the prototype preference endpoint is called.

### Not durably persisted by the active client

- Catalog entries or their collection membership/order.
- Selected illustration cards are transient UI state; semantic tags are the durable preference.
- Current location coordinates, resolved locality/city, and search radius.
- Followed demo barbers and discovery filters.
- Current onboarding step and completion state.
- Avatar removal and re-crop edits made to an already-saved image.

### Important schema/source distinctions

- SQL refresh_tokens exists but the current session flow uses Redis.
- The PostGIS locations/barber_location_assignments tables are designed for barber/business locations; they are not populated by the client's current location UI.
- The client profile aggregate has some location and completion fields, but the current command/event set does not fully write them.
- Barber location indexes, shop/booking scaffolding and empty projection files are not proof of working product workflows.

## Pre-M0 cleanup

The immediate plan is to close the gaps in existing implementation before starting new feature development. See [Pre-M0 cleanup roadmap](roadmap.md).

1. Establish a truthful local test/build baseline and reconcile the open structural PR.
2. Make signup, verification, session and profile initialization recoverable.
3. Complete profile restoration and the avatar lifecycle.
4. Replace the duplicate haircut mockups with the accepted PostgreSQL catalog and connect semantic-tag save/restore without changing the existing CQRS event.
5. Complete location resolution through the existing local Nominatim service and persist the confirmed client search area.
6. Replace demo barber cards with suggestions backed by real, manually provisioned barber profiles and stored locations.
7. Close onboarding navigation/resume/completion and the minimal client landing path.
8. Verify native Android/iOS integrations and release configuration.
9. Remove or quarantine duplicate/unused scaffolding only after reference checks.

No phase is considered complete based solely on code presence.

## Onboarding completion objective

The current repository already defines a self-hosted Nominatim service in server/docker-compose.yml. The container uses mediagis/nominatim:5.3, exposes host port 127.0.0.1:8081, persists its data in nominatim_data and includes a /status health check. The committed environment example describes an Algeria Geofabrik address import. The application does not yet call this service.

The agreed completion roadmap includes reverse-resolving device coordinates through this local service, user confirmation/correction, persistence of the confirmed search location/radius, and real barber suggestions. Initial barber profiles will be provisioned manually in the canonical profile/location model so later barber onboarding can populate the same structures. No barber self-onboarding or shop-management UI is included now.

See [Complete client onboarding roadmap](roadmap.md) for the A0–A6 sequence and [the implementation audit](../audits/server-client-implementation-audit-2026-12-09.md) for source findings.

## PR reconciliation

All open pull requests present during the 2026-12-10 review were merged:

- [PR #3 — Normalize repository module structure](https://github.com/ELHouGC/barberaus/pull/3): merged as a5337d5c0099c7f599b9064132f910018e11210b. Its stale saga import was corrected before merge.
- [PR #2 — Restore persisted client profile](https://github.com/ELHouGC/barberaus/pull/2): merged as eb8099e7692f328d002b37ae44fcf59c85b42a67.
- [PR #4 — Implementation audit and onboarding roadmap](https://github.com/ELHouGC/barberaus/pull/4): documentation-only, merged as cf095c315230fbbb468b4ecb9aeeab40a47acbda.

No open PRs remained at the end of this review. Runtime verification is still outstanding and is the remaining A0 work.

## Verification and working rules

- Reproduce the README-reported duplicate projection failure and record the full cargo test summary.
- Run cd server && cargo test and cd client && npm run build locally; exact outcomes must be recorded.
- Native Android/iOS build and device tests are separate required evidence.
- No GitHub Actions workflows by default; the product owner chose local verification to conserve Actions minutes.
- Do not merge a PR without explicit product-owner approval.
