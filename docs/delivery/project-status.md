# Barberaus — Project Status

**Snapshot date:** 2026-12-22  
**Main HEAD after integration:** `36293f3816f6978f50876e3d90fe53a7d0905443`  
**Merged implementation PRs:** #17–#23  
**Merged documentation PR:** #24  
**Current implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop foundation and membership join/invitation workflows](https://github.com/ELHouGC/barberaus/pull/25), draft and unmerged  
**Latest implementation code HEAD:** `f83dfa4c2f49e887fd2572d22a325da2865eb21d` (documentation updates follow this code commit)  
**Latest full-suite verified code HEAD:** `46a8a3536b486e3238b82d1215d2fa2379ec9171` — **147 passed, 0 failed, 3 ignored**  
**Latest targeted BarberProfile/PostgreSQL E2E verified code HEAD:** `46a8a3536b486e3238b82d1215d2fa2379ec9171` — **1 passed, 0 failed**  
**Current next slice:** verify the newly implemented owner-scoped mobile-area list/replace API locally (focused tests, PostgreSQL E2E and `cargo fmt --check`), then implement unified shop/mobile discovery. The new API has not yet been run locally. After the remaining B2 domain slices, B2 backend finalization includes ADR-0008 selected-shop context design, server-side tenant-authorization review/completion and cross-tenant tests before backend acceptance.  **Latest user-reported local run:** `cargo test mobile_service` **11 passed**; BarberProfile/PostgreSQL E2E **1 passed**; full `cargo test` **147 passed, 0 failed, 3 ignored**. The checked-out E2E still imports `BarberProfileCommand`, while the current PR branch E2E has moved to the application-level owner-scoped API path; the test listing also omits the new API DTO, unsupported-boundary and unauthenticated GET/PUT tests. Treat the reported run as verification of the earlier baseline, not the latest API implementation. Pull the current branch before re-running `cargo fmt --check` and tests.  
**Current milestone:** B2 — Shops, memberships, branches and local mobile service areas  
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
| Initial barber onboarding | Merged in PR #23; backend architecture correction verified on PR #25 branch | The original direct-SQL create path has been replaced by BarberProfileAggregate and a transactional profile/audit projection. Profile ownership is mandatory. Backend profile correction passed the user-reported full suite and dedicated profile/shop E2Es; latest Android fixes still need focused retesting. |
| B2 BarberProfile lifecycle | Implemented and locally verified on PR #25 branch | User ran the full suite: **122 passed, 0 failed, 1 ignored**; BarberProfile projection E2E **1 passed**; Shop/PostGIS E2E **1 passed**. BarberProfileAggregate is keyed by deterministic barber_id; its transactional profile/audit projection enforces mandatory account ownership. Recovery is synchronous replay-on-access, not a background worker. |
| B2.1 shop foundation | Implemented on PR #25 branch | Shop aggregate/events, normalized PostGIS projection, application service and authenticated shop/branch routes. Projection replay, shop-create idempotency and branch projection checks were user-verified at code HEAD `8fbae02`: regular Cargo tests 107 passed / 0 failed / 1 ignored; dedicated PostgreSQL/PostGIS E2E 1 passed / 0 failed. |
| B2.2 membership lifecycle | Implemented and locally verified on PR #25 branch | At HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011`, the user ran `cargo fmt`, then `cargo test`: **122 passed, 0 failed, 1 ignored**; the dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records`: **1 passed, 0 failed**. Coverage includes join requests, shop invitations, manager grants, membership termination/voluntary leave, the active roster, two-party ownership transfer, and atomic cancellation of a pending transfer when the proposed owner leaves or is terminated. |
| B2 shop publication/visibility/closure | Implemented and locally verified | User-reported full suite: **127 passed, 0 failed, 2 ignored**; dedicated Shop/PostgreSQL/PostGIS E2E: **1 passed**. Covers private publication, visibility independence, reversible closure and closed-shop guards. |
| B2 barber-to-branch assignments | Implemented and locally verified on PR #25 branch | Full `cargo test`: **132 passed, 0 failed, 2 ignored** at parent HEAD `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`; after a test-only audit-count correction, dedicated Shop/PostgreSQL/PostGIS E2E: **1 passed, 0 failed** at HEAD `72b0251a57ce4670816737b632e1da03950106c7`. Covers assignment lifecycle, branch deactivation, membership-exit cleanup, history reads and transactional projection. |
| B2 local mobile service areas | Resolver, shared PostGIS catalogue/relation and BarberProfile selection are user-verified; owner-scoped API implemented in code, local verification pending | The five focused catalogue tests passed; selection verification at code HEAD `46a8a3536b486e3238b82d1215d2fa2379ec9171`: focused `cargo test mobile_service -- --nocapture` **11 passed, 0 failed**; extended BarberProfile/PostgreSQL E2E **1 passed, 0 failed**; full `cargo test` **147 passed, 0 failed, 3 ignored**. The aggregate rejects duplicate/nil IDs, canonicalizes order, emits no event for identical selections, and clears the mobile offer on an empty set. The custom projection atomically replaces the selected-area relation and writes the profile timestamp/audit event. The owner-scoped `GET`/`PUT /api/v1/me/barber-profile/mobile-service-areas` API now uses the authenticated account identity, server-side OSM resolution and complete-set replacement. Unsupported or unresolved non-administrative objects return a specific field validation error. DTO and unauthenticated-route tests plus a broader PostgreSQL E2E have been added; the E2E covers profile isolation, shared and overlapping areas, point coverage, idempotency, clearing and projection-failure/replay-on-read recovery. These new tests have not been run locally. Re-run `cargo fmt --check` and the focused/full tests on the current branch. Unified shop/mobile discovery remains unimplemented. |
| Shop tenant context and multi-shop switching | Not implemented; proposed B2 backend-finalization work | The current session supports only `CLIENT`/`BARBER` workspaces. Finalize the selected-shop context contract and complete any missing server-side tenant enforcement/tests before B2 backend acceptance. Integrate the picker/switching/navigation in the subsequent B2 frontend pass, before B3 shop/branch-scoped service workflows. See [ADR-0008](decisions/ADR-0008-shop-tenant-context-and-switching.md). |
| B2 unified shop/mobile discovery | Not implemented | Public discovery must combine published + visible shops, active confirmed branches and eligible assigned listed barbers with any configured local mobile-service area, deduplicating barber results. |
| B2 map UI | Deferred to the B2 frontend integration pass | MapLibre GL JS and Stadia vector tiles are documented; credential provisioning, secure native-to-WebView handoff, map UI and branch pin confirmation remain frontend/platform integration work after backend completion. |
| Service catalogue | Not implemented; B3 | Specialties are not bookable services. |
| Availability and schedules | Not implemented; B4 | No schedule/exception/slot model. |
| Booking workflow | Not implemented; B5 | No reservation lifecycle or booking UX. |
| Community sharing | Deferred | Product direction documented; no feed/publishing/sharing implementation. |

## B2 shop lifecycle architecture

See [ADR-0005 — Shop publication, visibility and reversible closure](decisions/ADR-0005-shop-publication-visibility-and-closure.md) and [ADR-0006 — Barber-to-branch assignments](decisions/ADR-0006-barber-to-branch-assignments.md).

- `ShopAggregate` owns publication (`draft → published`), owner-controlled public visibility, and reversible closure.
- `ShopClosed` records the prior state; `ShopReopened` restores it. A closed draft reopens as draft, not published.
- Public visibility is an independent preference. A draft remains private, and a closed shop remains unavailable even when its preference is enabled.
- Projection updates `shops.status`, `shops.public_visibility_enabled` and `shops.closed_at`, plus the shop audit timeline in the same transaction. Existing schema columns are reused; no migration was added.
- The user verified this slice: **127 passed / 0 failed / 2 ignored**; Shop/PostgreSQL/PostGIS E2E **1 passed**. Public discovery filtering remains later work.

## B2 branch assignment architecture

- `ShopAggregate` owns assignment requests, approval/rejection, withdrawal, voluntary/administrative ending and retained assignment state.
- Assignments reference `membership_id` and `branch_id`; BarberProfileAggregate is not used to duplicate shop-scoped relationship events. ShopApp verifies account-owned barber-profile identity at request time.
- The owner or active manager can review assignment requests. A manager cannot end the owner's or another manager's assignment.
- Branch deactivation cancels pending assignment requests. Active assignments remain retained, but discovery must exclude deactivated branches; branch reactivation makes their active assignments eligible again without recreating them.
- Membership termination or leave cancels that member's pending assignments and ends active assignments in the same event/projection transaction.
- The assignment code and migration are user-verified locally; full suite passed at the parent commit and the dedicated PostgreSQL/PostGIS E2E passed again after the test-only audit expectation correction.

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
- Shop invitations, recipient inbox and invitee acceptance/decline are implemented. The manager-grant lifecycle is also implemented and locally verified: owner appointment by public `barber_id`, invitee acceptance/decline, owner cancellation/revocation, retained grant history, recipient-scoped inbox, owner grant listing, effective `is_manager` summary state, and active-manager join-request review. Membership termination, voluntary leave, roster and two-party ownership transfer are also locally verified.
- Shop publication, visibility and reversible closure are locally verified: the user reported **127 passed, 0 failed, 2 ignored** and the dedicated Shop/PostgreSQL/PostGIS E2E **1 passed**.
- Branch assignments are implemented and locally verified. Remaining B2 backend work is local verification of the owner-scoped mobile-service-area API, unified shop/mobile discovery, notification/account-deletion integration, and selected-shop tenant-context/server-side authorization finalization under ADR-0008. Map UI and Stadia integration belong to the frontend pass after the B2 backend is complete.

## Geographic and map architecture

- Barberaus is designed for worldwide availability. The Algeria-only Nominatim development extract is a local storage/compute constraint, not a product limitation.
- Nominatim/OSM is the current geocoding source. The mobile-area model remains country-neutral and should use canonical application PostGIS geometry where required.
- Map renderer: MapLibre GL JS in the Vue/Tauri WebView. Initial hosted vector-tile provider target: Stadia Maps, replaceable by configuration.
- Stadia source zoom, provisional camera overzoom, client-local cache, no server tile proxy/cache, no prefetch/offline packs, attribution, credentials and credit alerts are recorded in ADR-0001.
- Android/iOS WebView WebGL2 verification and a production-safe credential strategy remain outstanding.

## Current execution state

The user verified the shop publication/visibility/closure slice after the BarberProfile and membership/ownership baseline: **127 passed, 0 failed, 2 ignored**; the Shop/PostgreSQL/PostGIS E2E reported **1 passed**. The subsequent branch-assignment slice is also user-verified: the full suite passed at parent HEAD `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad` (**132 passed, 0 failed, 2 ignored**), and the dedicated Shop/PostgreSQL/PostGIS E2E passed at corrected HEAD `72b0251a57ce4670816737b632e1da03950106c7` (**1 passed, 0 failed**). PR #25 remains draft and unmerged.

## Verification and working rules

- Earlier B2.1 baseline at `8fbae02`: **107 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**.
- Latest user-reported full-suite verification before the shop lifecycle slice: `cargo test` **122 passed, 0 failed, 1 ignored**; dedicated BarberProfile and Shop/PostGIS E2Es each **1 passed**. This verifies the event-sourced BarberProfile correction together with the prior shop membership/manager/ownership work.
- The formatting-only commit `f733cd6` is pushed on top of the verified implementation and test-cleanup changes.
- Verified mobile-area foundation: resolver, shared PostGIS catalogue/relation and BarberProfile-owned selection. At code HEAD `46a8a3536b486e3238b82d1215d2fa2379ec9171`, user-reported results were: focused mobile-service tests **11 passed, 0 failed**; BarberProfile/PostgreSQL E2E **1 passed, 0 failed**; full `cargo test` **147 passed, 0 failed, 3 ignored**. The first E2E decoder mismatch was corrected in `6fe11e8`. The owner-scoped `GET`/`PUT /api/v1/me/barber-profile/mobile-service-areas` API and associated DTO, repository, application-service, route-auth and PostgreSQL E2E changes are now in code but await local verification. Run `cargo fmt --check`, focused tests and the dedicated E2E on the current branch HEAD. Unified shop/mobile discovery and notification/account-deletion integration remain. Barber-to-branch assignment lifecycle, migration, projections and expanded E2E are user-verified.
- Agreed sequence: complete B2 backend APIs, lifecycle rules, persistence and tests; then integrate B2 workflows in the frontend (including MapLibre/Stadia); then start B3 service catalogue work.
- Shop tenant context and multi-shop switching are not implemented. ADR-0008 records the proposed architecture and places its contract design plus server-side tenant-authorization finalization in B2 backend close-out, before backend acceptance. The selected-shop picker and switching UX belong to the subsequent B2 frontend integration pass; do not defer tenant isolation until after B3 or B5.
- Agreed sequence: complete all B2 backend APIs, lifecycle rules, persistence and tests; then integrate the B2 workflows in the frontend (including MapLibre/Stadia); then start B3 service catalogue work.
- The earlier reported run emitted two compiler warnings. The user deferred their review; they do not block this implementation pass.
- Branch-assignment verification: full `cargo test` **132 passed, 0 failed, 2 ignored** at `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`; targeted PostgreSQL/PostGIS E2E **1 passed, 0 failed** at corrected HEAD `72b0251a57ce4670816737b632e1da03950106c7`. The full suite preceded a test-only assertion correction; the E2E was rerun on the corrected HEAD.
- Do not add GitHub Actions workflows; local verification is preferred.
- Report implementation and verification separately.
- No PR is merged without explicit product-owner approval.
