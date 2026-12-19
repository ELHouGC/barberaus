# Barberaus — Project Status

**Snapshot date:** 2026-12-19  
**Main HEAD after integration:** `36293f3816f6978f50876e3d90fe53a7d0905443`  
**Merged implementation PRs:** #17–#23  
**Merged documentation PR:** #24  
**Current implementation branch:** `feat/b2-shop-domain-foundation` (latest implementation HEAD `8fbae02fa3fe3efbfd90df92ea437d2e7fa68553`)  
**Current milestone:** **B2 — Shops, memberships, branches, mobile coverage**  
**B2 work in progress:** [PR #25 — Shop and first-branch foundation](https://github.com/ELHouGC/barberaus/pull/25), draft; not merged  
**Later order:** B3 services → B4 availability/schedules → B5 booking  
**Deferred:** payments, cancellations, reviews, business analytics, Backoffice support workflows, community sharing

## Recent integration

| PR | Result | Scope |
|---|---|---|
| [#22](https://github.com/ELHouGC/barberaus/pull/22) | Merged — `3fb423b` | Canonical barber ownership and workspace context/switching |
| [#23](https://github.com/ELHouGC/barberaus/pull/23) | Merged — `c9c9fd8` | Owned barber-profile creation, specialties and initial Barber workspace |
| [#24](https://github.com/ELHouGC/barberaus/pull/24) | Merged — `36293f3` | Product roadmap, worldwide location scope, account deletion rules and MapLibre/Stadia architecture documentation |

The latest PR #23 Android fixes still need the user's focused device retest:
- [Use current barber capability in the client home card](https://github.com/ELHouGC/barberaus/commit/6762a97c4ed83ecf42f4ace3e23d062b72ef42d8)
- [Refresh the client projection on workspace return](https://github.com/ELHouGC/barberaus/commit/eb0293b7becb808003062af4a1fe6736b387f9fb)
- [Refresh the client projection after onboarding](https://github.com/ELHouGC/barberaus/commit/cab63b70ed7733a2c52d97852147675ee5586d5b)

Before B2, the user reported 100 Rust tests passing. On the B2.1 baseline before the latest recovery changes, the user reported 106 regular tests passing at `efc09cf` and the original PostgreSQL/PostGIS projection E2E test passing 1/1 at `da22b40`. The newer replay/idempotency implementation and expanded E2E test are awaiting local verification. These backend tests do not verify the later PR #23 Android UI fixes, which still need focused device retesting.

## Current implementation

| Area | Status | Evidence / boundary |
|---|---|---|
| Authentication and recovery | Implemented on main | Signup, verification, sessions and profile recovery. Some worker restart/lease-recovery checks remain deferred. |
| Client avatar lifecycle | Implemented on main | Cloudinary upload, replacement, crop metadata and cleanup workflow. User confirmed Android gallery save/re-crop flow. |
| Style preferences | Implemented on main | Database-backed haircut inspiration catalogue; semantic preference tags are persisted. Asset licensing review remains. |
| Location resolution | Implemented on main | Self-hosted Nominatim reverse lookup and text search; Android location-permission path integrated. iOS device verification remains. |
| Barber discovery and follows | Implemented on main | Normalized `barber_profiles` and client follow projection; existing direct location search still needs the B2 branch/mobile paths. |
| Capability/workspace separation | Merged in PR #22 | Canonical barber ownership, typed workspace context and protected switching. |
| Initial barber onboarding | Merged in PR #23 | Owned barber profile creation, specialties and minimal Barber workspace. Latest focused Android fixes still need retest. |
| B2 shop foundation | In progress on `feat/b2-shop-domain-foundation` | Initial migration, Shop aggregate/events, relational projections, application service, authenticated shop/branch endpoints and focused tests are pushed. Added retry-on-access projection replay/head verification, stable owner-scoped UUID idempotency for shop creation, and pre/post projection confirmation for branch mutations. Updated regular tests and the expanded PostgreSQL/PostGIS E2E test are pending local verification. |
| B2 membership lifecycle | Not implemented | Join requests, shop invitations, manager permissions, transfer, departure and termination remain future B2 work. |
| B2 barber-to-branch assignments | Not implemented | Approval/rejection, eligible barber rules and discovery visibility remain future B2 work. |
| B2 mobile coverage | Not implemented | Worldwide Nominatim/OSM administrative-object and boundary contract remains to be inspected/extended. |
| B2 map UI | Not implemented | MapLibre GL JS and Stadia vector tiles are documented; no frontend map dependency or tile credentials have been added. |
| Service catalogue | Not implemented; B3 | Specialties are not bookable services. |
| Availability and schedules | Not implemented; B4 | No schedule/exception/slot model. `barber_profiles.available` is not an availability engine. |
| Booking workflow | Not implemented; B5 | No reservation lifecycle or booking UX. |
| Community sharing | Deferred | Product direction documented; no feed/publishing/sharing implementation. |

## B2 foundation currently on the feature branch

- `shops`, `shop_memberships`, `shop_branches` and `shop_audit_events) migration, designed for a clean empty-development-database migration run.
- `ShopAggregate` and versioned domain events for shop creation, branch addition, reversible deactivation and reactivation.
- Shop event projection into normalized relational tables and the existing PostGIS `locations` table.
- Shop read repository and application service. Initial shop creation is limited to accounts that own a barber profile.
- Authenticated endpoints:
  - `GET /api/v1/me/shops`
  - `POST /api/v1/me/shops`
  - `POST /api/v1/me/shops/{shop_id}/branches`
  - `POST /api/v1/me/shops/{shop_id}/branches/{branch_id}/deactivate`
  - `POST /api/v1/me/shops/{shop_id}/branches/{branch_id}/reactivate`
- Current branch-management commands are owner-only. Manager permissions and the full membership/assignment workflows are not yet implemented.
- Tests cover private draft creation, explicit pin confirmation, WGS84 validation, owner authorization, case-insensitive branch-name uniqueness, reversible deactivation and existing route validation. User reported 107 tests passing before the latest cleanup; rerun after pulling the newest commit.

### Known implementation limitation

The CQRS query dispatch contract still does not return projection errors directly to command callers. The application now detects lag by comparing the `events` stream head with `shop_audit_events`, and replays the event stream when needed before returning success. This is retry-on-access recovery, not a continuously running worker or durable retry queue; an event remains committed if a projection error occurs and the retry also fails. The expanded E2E scenario exercises all shop lifecycle commands through `ShopApp` and verifies retry-based recovery/idempotency; it is still pending local execution.

## Geographic and map architecture

- Barberaus is designed for worldwide availability. The current Algeria-only Nominatim development extract is a local storage/compute constraint, not a product limitation; re-import a suitable extract when required.
- Nominatim/OSM is the existing geocoding and administrative-object source. Keep the mobile-area model country-neutral and persist canonical coverage geometry in application PostGIS where required.
- Map renderer: MapLibre GL JS in the Vue/Tauri WebView. Initial hosted vector-tile provider target: Stadia Maps, replaceable by configuration.
- Stadia native source zoom, provisional camera overzoom, client-local cache, no server tile proxy/cache, no prefetch/offline packs, attribution, credentials and credit alerts are recorded in ADR-0001.
- Actual Android/iOS WebView WebGL2 verification and a production-safe credential strategy remain outstanding.

## Verification and working rules

- Historical baseline before the latest recovery changes: user-reported regular suite **106 passed, 0 failed** at `efc09cf`; original PostgreSQL/PostGIS projection E2E **1 passed, 0 failed** at `da22b40`.
- Latest code adds replay-on-access recovery and create-shop idempotency; its expanded E2E test and regular suite have not yet been rerun.
- Do not add GitHub Actions workflows; local verification is preferred.
- Report implementation and verification separately.
- No PR is merged without Ahmed's explicit approval.
