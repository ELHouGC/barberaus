# Barberaus — Project Status

**Snapshot date:** 2026-12-09  
**Inspected source baseline:** main at ddbe618d06f7d5037f3df4261537a6a803318e9e  
**Current release focus:** V1 — Client onboarding and profile management  
**Overall status:** Early-stage; implementation is fragmented and needs a pre-M0 cleanup before further feature work.

> This status is based on source inspection, not runtime verification. No Cargo tests, npm build, PostgreSQL migration, Redis integration test, Android build, iOS build, or physical-device test was run as part of this audit.

## Product/platform decisions

- **Confirmed:** V1 is the client application for Android and iOS only.
- **Confirmed:** A future barber/shop management system is intended to support desktop and mobile.
- **Not decided:** The future management system's exact app boundaries, user roles, shared UI strategy, and desktop/native implementation.
- **Not a V1 requirement:** Web or desktop distribution of the client application.
- **Not a V1 requirement by default:** Live barber discovery, shop management, booking, notifications, or payments unless separately approved.

## Current implementation snapshot

The table distinguishes source code presence, active client integration, and durable storage. A route/component is not considered a completed workflow merely because it exists.

| Capability | Observed state | Persistence/integration notes |
|---|---|---|
| Signup and login | Real connected happy paths | Credentials and account state persist across PostgreSQL and CQRS, but failure recovery is incomplete. |
| Email verification | Connected but incomplete | Code/hash state is in PostgreSQL; event-store activation and profile initialization can get out of sync; client resend UX is absent. |
| Session refresh/logout | Real Redis-backed flow | Client calls refresh on startup and after eligible 401s; refresh rotation is not atomic and cookie parity/security need work. |
| Client profile creation | Partial | Verification saga initializes profile; saga failure has no durable retry/reconciliation. |
| Profile read/restore | Missing on audited main | PR #2 proposes a profile read path and client hydration but is open/unmerged and not locally verified. |
| Avatar first upload | Connected write path | Signed Cloudinary upload plus URL/crop metadata in CQRS/view; no complete read/replace/remove/retry lifecycle on main. |
| Haircut catalog | Mockup on both sides | Rust constants and a separate Vue hardcoded list; no PostgreSQL catalog schema, repository, seed data, or client catalog API integration. IDs differ between the two lists. |
| Haircut preference save | Backend prototype only | API resolves IDs through static constants and stores semantic tags; active client does not call it; original selected photo IDs are discarded. |
| Haircut preference restore | Incomplete | Projection stores tags but not exact photo IDs, so chosen cards cannot be reconstructed reliably. |
| Location permission/GPS | Native code present; app-level flow partial | Client obtains coordinates but holds them in in-memory state; no reverse-geocoding or durable profile write. |
| Nominatim | Infrastructure intention only | Repository has a self-hosted Algeria OSM environment example; no app adapter, API route, configured base URL, or verified running instance. |
| Barber discovery | Demo UI only | Static profiles, ratings, distances, services, availability, and filtering. |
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
- Exact selected haircut photo IDs.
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
4. Replace the haircut catalog mockup with a database-backed catalog and complete exact preference persistence in backend and frontend.
5. Close onboarding navigation/resume/completion and the client landing path.
6. Verify native Android/iOS integrations and release configuration.
7. Remove or quarantine duplicate/unused scaffolding only after reference checks.

No phase is considered complete based solely on code presence.

## First feature after cleanup

After the pre-M0 cleanup is closed, the first new feature should be **Nominatim position resolution (reverse geocoding)**. The client already obtains coordinates; the next missing behavior is resolving those coordinates into a locality/administrative area through a configurable backend integration, showing the candidate to the user, and deciding what confirmed location is persisted.

The repository's Nominatim environment sample describes a possible self-hosted Algeria instance, but the app does not yet call it. The intended instance and runtime base URL must be confirmed before implementation. The public Nominatim service has strict usage conditions; see [the official policy](https://operations.osmfoundation.org/policies/nominatim/).

This is position-to-place resolution only; it does not authorize barber search, autocomplete, maps or booking.

## Open pull requests (separate from audited main)

- [PR #2 — Restore persisted client profile](https://github.com/ELHouGC/barberaus/pull/2): open/unmerged at this snapshot. Its profile contract returns semantic tags but does not restore exact selected haircut photo IDs.
- [PR #3 — Normalize repository module structure](https://github.com/ELHouGC/barberaus/pull/3): open/unmerged at this snapshot. Its rename from segas to sagas leaves a stale import in server/src/cqrs.rs and needs correction before it is safe.
- [PR #4 — Server-to-client implementation audit and pre-M0 plan](https://github.com/ELHouGC/barberaus/pull/4): documentation-only review PR; open/unmerged at this snapshot.

No PR has been merged as part of this audit or roadmap update.

## Verification and working rules

- Reproduce the README-reported duplicate projection failure and record the full cargo test summary.
- Run cd server && cargo test and cd client && npm run build locally; exact outcomes must be recorded.
- Native Android/iOS build and device tests are separate required evidence.
- No GitHub Actions workflows by default; the product owner chose local verification to conserve Actions minutes.
- Do not merge a PR without explicit product-owner approval.
