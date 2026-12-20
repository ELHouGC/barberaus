# Barberaus — Project Status

**Snapshot date:** 2026-12-20  
**Main HEAD after integration:** `36293f3816f6978f50876e3d90fe53a7d0905443`  
**Merged implementation PRs:** #17–#23  
**Merged documentation PR:** #24  
**Current implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop foundation and membership join/invitation workflows](https://github.com/ELHouGC/barberaus/pull/25), draft and unmerged  
**Latest implementation source/migration HEAD:** `830adafb23c66a56e7e2dbbf1b5ce1f74dfd67af`  
**Latest user-verified B2 branch HEAD:** `7bee38ff1add131c0627f49f0c185d12f82b4112`  
**Current milestone:** B2 — Shops, memberships, branches and mobile coverage  
**Later order:** B3 services → B4 availability/schedules → B5 booking  
**Deferred:** payments, cancellations, reviews, analytics, Backoffice support workflows and community sharing

## Recent integration

| PR | Result | Scope |
|---|---|---|
| [#22](https://github.com/ELHouGC/barberaus/pull/22) | Merged — `3fb423b` | Canonical barber ownership and workspace context/switching |
| [#23](https://github.com/ELHouGC/barberaus/pull/23) | Merged — `c9c9fd8` | Owned barber-profile creation, specialties and initial Barber workspace |
| [#24](https://github.com/ELHouGC/barberaus/pull/24) | Merged — `36293f3` | Product roadmap, worldwide location scope, account-deletion rules and MapLibre/Stadia architecture |

The latest PR #23 Android feed fixes still need focused device retesting. These are separate from the B2 server work:
- `6762a97` — use current barber capability in the client home card.
- `eb0293b` — refresh client projection on workspace return.
- `cab63b7` — refresh client projection after onboarding.

## Current implementation

| Area | Status | Evidence / boundary |
|---|---|---|
| Authentication and recovery | Implemented on main | Signup, verification, sessions and profile recovery. Some worker restart/lease-recovery checks remain deferred. |
| Client avatar lifecycle | Implemented on main | Cloudinary upload, replacement, crop metadata and cleanup workflow. User confirmed Android gallery save/re-crop flow. |
| Style preferences | Implemented on main | Database-backed haircut inspiration catalogue; semantic preference tags persist. Asset licensing review remains. |
| Location resolution | Implemented on main | Self-hosted Nominatim reverse lookup and text search; Android permission path integrated. iOS device verification remains. |
| Barber discovery and follows | Implemented on main | Normalized barber profiles and client follow projection. Discovery still needs shop-branch and mobile-coverage paths. |
| Capability/workspace separation | Merged in PR #22 | Canonical barber ownership, typed workspace context and protected switching. |
| Initial barber onboarding | Merged in PR #23 | Owned barber-profile creation, specialties and minimal Barber workspace. Latest focused Android fixes still need retest. |
| B2.1 shop foundation | Implemented on PR #25 branch | Shop aggregate/events, normalized PostGIS projection, application service and authenticated shop/branch routes. Projection replay, shop-create idempotency and branch projection checks were user-verified at code HEAD `8fbae02`: regular Cargo tests 107 passed / 0 failed / 1 ignored; dedicated PostgreSQL/PostGIS E2E 1 passed / 0 failed. |
| B2.2 membership lifecycle | Join requests and barber invitations locally verified; manager-grant lifecycle implemented, local verification pending | Migrations `20261219100000_b2_membership_lifecycle.sql` and `20261220120000_b2_shop_invitation_inbox_index.sql` provide retained membership and manager-permission records. At verified code HEAD `7bee38f`, the user reported **115 passed, 0 failed, 1 ignored** and the dedicated PostgreSQL/PostGIS E2E **1 passed**. The next code slice adds owner-issued manager invitations by public `barber_id`, invitee acceptance/decline, owner cancellation/revocation, an account-scoped inbox, owner manager-grant listing, effective `is_manager` shop-summary state, and active-manager approval/rejection of barber join requests. These additions are unverified locally. Membership termination/leave and ownership transfer remain unimplemented. |
| B2 barber-to-branch assignments | Not implemented | Explicit requests, approval/rejection, retained assignment history and eligibility-driven discovery remain future B2 work. |
| B2 mobile coverage | Not implemented | Worldwide Nominatim/OSM administrative-object and boundary contract remains to be inspected/extended. |
| B2 map UI | Not implemented | MapLibre GL JS and Stadia vector tiles are documented; no frontend map dependency or tile credentials have been added. |
| Service catalogue | Not implemented; B3 | Specialties are not bookable services. |
| Availability and schedules | Not implemented; B4 | No schedule/exception/slot model. |
| Booking workflow | Not implemented; B5 | No reservation lifecycle or booking UX. |
| Community sharing | Deferred | Product direction documented; no feed/publishing/sharing implementation. |

## B2.1 architecture and recovery

- Shop identity is separate from barber profile identity and account views.
- `shops`, `shop_memberships`, `shop_branches` and `shop_audit_events` are normalized relational projections.
- Branches reuse canonical PostGIS `locations`.
- Shops use a custom `cqrs_es::Query<ShopAggregate>` because one event updates multiple relational tables and PostGIS in one transaction. `GenericQuery` remains for simple JSONB `AccountView` projections.
- CQRS query dispatch does not return projection errors directly to command callers. Application-level event/projection head checks and ordered replay repair incomplete projections on access. This is retry-on-access recovery, not a background worker or durable retry queue.
- Shop creation requires an owner-scoped UUID `Idempotency-Key`; same-intent retries resolve to stable IDs and different payloads conflict.
- PR #25 remains draft and unmerged pending product-owner review.

## B2.2 membership model and first workflow

See [ADR-0003](decisions/ADR-0003-shop-membership-and-ownership-lifecycle.md).

- `shop_memberships` records join requests, invitations, active membership and retained terminal history. Rejoining uses a new membership ID.
- `shop_manager_grants` models manager authority as a separate permission lifecycle linked to an existing barber membership.
- `shop_ownership_transfers` records a two-party proposal to an existing active member.
- Implemented on the branch: barber join request, owner approval/rejection, applicant withdrawal, owner/active-manager-filtered pending-request list, aggregate membership state, events and transactional projections.
- The request workflow checks that applicants own a barber profile. Join-request review is owner- or active-manager-authorized; manager authority is read from the current grant plus active barber membership. The applicant alone can withdraw their pending request.
- New domain tests and the expanded PostgreSQL/PostGIS E2E cover the first workflow. The user verified branch HEAD `24ed7cd357d4b0e4f50010176ce145d9775e75ac`: regular suite **111 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**. The E2E applied the complete migration sequence and exercised request submission, approval, rejection, withdrawal and visibility/eligibility guards.
- Authentication identifies the caller; shop role is checked by the aggregate or an explicit server-side repository query, never from client-supplied role data.
- Shop invitations, recipient inbox and invitee acceptance/decline are implemented and locally verified at `7bee38f` (115 passing unit/integration tests plus the dedicated PostgreSQL/PostGIS E2E). Manager-grant invitation/acceptance/decline/cancellation/revocation and manager-authorized join-request review have since been implemented at code HEAD `830adafb23c66a56e7e2dbbf1b5ce1f74dfd67af`, but their new tests and projections are pending local verification. Two compiler warnings from the earlier verified run remain deferred for later review. Membership termination/leave and ownership transfer remain unimplemented. Assignment approval/discoverability, mobile coverage and map UI are separate later B2 slices.

## Geographic and map architecture

- Barberaus is designed for worldwide availability. The Algeria-only Nominatim development extract is a local storage/compute constraint, not a product limitation.
- Nominatim/OSM is the current geocoding source. The mobile-area model remains country-neutral and should use canonical application PostGIS geometry where required.
- Map renderer: MapLibre GL JS in the Vue/Tauri WebView. Initial hosted vector-tile provider target: Stadia Maps, replaceable by configuration.
- Stadia source zoom, provisional camera overzoom, client-local cache, no server tile proxy/cache, no prefetch/offline packs, attribution, credentials and credit alerts are recorded in ADR-0001.
- Android/iOS WebView WebGL2 verification and a production-safe credential strategy remain outstanding.

## Current execution state

The B2.2 join-request and shop-invitation workflows, including the account-scoped pending inbox and invitee acceptance/decline, passed local verification at code HEAD `7bee38ff1add131c0627f49f0c185d12f82b4112`: `cargo test` reported **115 passed, 0 failed, 1 ignored**; the dedicated PostgreSQL/PostGIS E2E reported **1 passed, 0 failed**. Manager-grant lifecycle and manager-authorized request review have since been implemented at code HEAD `830adafb23c66a56e7e2dbbf1b5ce1f74dfd67af`; those additions are not yet locally verified. PR #25 remains draft and unmerged. Do not begin membership termination/leave or ownership transfer until separately selected.

## Verification and working rules

- Earlier B2.1 baseline at `8fbae02`: **107 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**.
- Latest user-reported verification at code HEAD `7bee38ff1add131c0627f49f0c185d12f82b4112` (2026-12-20): `cargo test` **115 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**. This verifies B2.1, join requests and barber invitations/inbox, but predates manager-grant implementation.
- Manager-grant domain, application, repository, projection, HTTP and E2E test additions at `830adafb23c66a56e7e2dbbf1b5ce1f74dfd67af` await local verification; do not treat the earlier passing test counts as verification of these new changes.
- The earlier reported run emitted two compiler warnings. The user deferred their review; they do not block this implementation pass.
- Do not add GitHub Actions workflows; local verification is preferred.
- Report implementation and verification separately.
- No PR is merged without explicit product-owner approval.
