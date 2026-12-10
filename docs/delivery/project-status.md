# Barberaus — Project Status

**Snapshot date:** 2026-12-09  
**Repository:** ELHouGC/barberaus  
**Inspected baseline:** main at ddbe618d06f7d5037f3df4261537a6a803318e9e  
**Current release focus:** V1 — Client onboarding and profile management  
**Overall status:** Early-stage; V1 foundation work remains.

> This snapshot includes the documentation foundation merged in PR #1 and the profile-restore implementation proposed in PR #2. Local Cargo/npm and native-platform checks have not been run by the assistant; the product owner performs local verification.

## Product/platform decisions

- **Confirmed:** V1 is the client application for **Android and iOS only**.
- **Confirmed:** A future barber/shop management system is intended to support **desktop and mobile**.
- **Not decided:** The future management system's exact app boundaries, user roles, shared UI strategy, and desktop/native implementation.
- **Not a V1 requirement:** Web or desktop distribution of the client application.
- **Not a V1 requirement:** Live barber discovery, shop management, booking, notifications, or payments unless separately approved.

## Current implementation snapshot

The following reflects the inspected public main source and its README documentation. “Implemented” means code/routes/UI are present; it does not imply production readiness or independent test verification.

| Capability | Observed state | Notes |
|---|---|---|
| Signup and login | Implemented | Rust API and Vue screens are connected. |
| Email verification | Implemented | Server supports verification and resend endpoint; client has no resend control. |
| Session refresh/logout | Implemented, review needed | Redis-backed refresh sessions and client refresh handling exist. Cookie parity/security needs attention. |
| Client profile creation | Partial | Email-verification saga initializes a client profile; avatar update path exists. |
| Profile read/restore | Implemented in PR #2; local verification pending | Authenticated profile endpoint and client hydration path; saved avatar restored after session refresh/login/verification. |
| Avatar upload | Write and read paths implemented in PR #2; local verification pending | Signed Cloudinary upload, server-side URL/folder validation, and persisted avatar retrieval. |
| Haircut style catalog | Implemented on backend | Public catalog endpoint exists. |
| Haircut preferences | Partial | Backend save endpoint exists; client UI still uses local state and does not call catalog/save endpoints. |
| Location | Partial | Client reads device coordinates and accepts local city input; coordinates/city are not persisted or used for search. |
| Barber discovery | Demo UI only | Cards, filters, ratings, distances, availability, and follows use local demo data. |
| Follow persistence | Missing | Follow logic is not exposed as a registered API route. |
| Barber/shop management | Deferred | Domain scaffolding exists, but no complete user workflow. |
| Booking/appointments | Deferred | No connected booking workflow or registered booking API. |
| Nominatim | Infrastructure present, app integration absent | Compose setup imports an Algeria OSM dataset; current API does not call Nominatim. |

## Existing implementation strengths

- Rust 2024, Axum, Tokio, SQLx, PostgreSQL, Redis.
- Existing separation between transport, application, domain, infrastructure, and projections.
- CQRS/event-sourcing foundations for account and client-profile behavior.
- Argon2 password hashing and JWT-based access tokens.
- Redis-backed refresh-session management.
- Email verification adapter: console in development and Resend in production.
- Signed direct Cloudinary upload flow.
- Vue 3, TypeScript, Pinia, Vue Router, and Vue I18n.
- Tauri 2 shell and native camera, gallery, geolocation, and location-settings integrations.

## Known issues and verification gaps

1. The root README reports **one failing projection test** involving duplicate style values in the projected view, with 36 other server tests passing at the time that README was written. This was not rerun during the documentation-only audit.
2. server/src/transport/http/auth_cookies.rs has a create/clear cookie mismatch: creation uses SameSite=Strict, clearing uses SameSite=Lax; the creation cookie does not include the Secure attribute despite nearby comments describing it. Treat this as a security/integration follow-up; do not silently change cookie policy without testing development and production behavior.
3. Database migrations are applied manually in filename order; there is no migration runner in the current server setup.
4. The client package defines a build command but no test, lint, or standalone type-check script. The build includes vue-tsc -b.
5. **Automation policy:** No GitHub Actions workflows were present in the inspected tree. This is intentional: the product owner prefers local verification to conserve GitHub Actions minutes. Do not add CI workflows unless this decision is explicitly changed.
6. Android/iOS native builds and device flows are not established by the repository documentation. Both platforms require real build and permission-flow verification before V1 release.
7. CORS currently lists local development origins. Production origin and cookie configuration require an intentional deployment configuration.
8. The /health handler reports process liveness only; it does not verify database or Redis readiness.

## Current documentation/delivery state

- Documentation foundation merged in PR #1.
- Profile read/restore implementation is proposed in PR #2; local backend/frontend verification is pending.
- No database migration, dependency, or CI workflow change is part of PR #2.
- The remaining task and local verification notes are in [next-task.md](next-task.md).
- The release sequence is in [roadmap.md](roadmap.md).

## Evidence discipline

When updating this file:
- Record the inspected commit SHA.
- Separate source observations from successful verification.
- Include exact test/build commands and outcomes.
- Link relevant PRs/issues when they exist.
- Do not mark a feature complete solely because code was added.
