# Barberaus — Project Status

**Snapshot date:** 2026-12-23  
**Main HEAD after integration:** `36293f3816f6978f50876e3d90fe53a7d0905443`  
**Merged implementation PRs:** #17–#23  
**Merged documentation PR:** #24  
**Current implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop foundation and membership join/invitation workflows](https://github.com/ELHouGC/barberaus/pull/25), draft and unmerged  
**Latest verified code/test HEAD:** `5049c55e25bdb5559c2dc7e5a7cced967cd1f4c6` (before these documentation-only commits; last code commit was formatting-only)  
**Latest full `cargo test`:** **153 passed, 0 failed, 4 ignored**.  
**Unified discovery PostgreSQL/PostGIS E2E:** **1 passed, 0 failed**, run separately because it is ignored by default.  
**Latest client build:** `cd client; npm run build` passed (`✓ built in 4.63s`). `cargo fmt --check` and `cargo test --no-run` also passed.  
**Accepted notification architecture:** ADR-0009 — PostgreSQL durable inbox/outbox, Redis Pub/Sub fan-out, authenticated Axum SSE foreground delivery and FCM/APNs background delivery. The implementation and Android/iOS transport proofs remain outstanding.  
**Current next slice:** specify the notification event/recipient matrix and transaction boundaries, then implement the durable inbox/outbox and first commit-safe lifecycle notification. Account deletion follows; ADR-0008 tenant-context/tenant-isolation finalization remains the final backend prerequisite.  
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
| Barber discovery and follows | Base profile/follow API on main; unified shop/mobile query implemented and locally verified in PR #25 | The query combines shop-branch radius eligibility and mobile polygon coverage, excludes ineligible shops/memberships/branches/profiles, and returns one barber with all matching arrangements. Dedicated PostgreSQL/PostGIS E2E: **1 passed, 0 failed**. |
| Capability/workspace separation | Merged in PR #22 | Canonical barber ownership, typed workspace context and protected switching. |
| Initial barber onboarding | Merged in PR #23; backend architecture correction verified on PR #25 branch | The original direct-SQL create path has been replaced by BarberProfileAggregate and a transactional profile/audit projection. Profile ownership is mandatory. Backend profile correction passed the user-reported full suite and dedicated profile/shop E2Es; latest Android fixes still need focused retesting. |
| B2 BarberProfile lifecycle | Implemented and locally verified on PR #25 branch | User ran the full suite: **122 passed, 0 failed, 1 ignored**; BarberProfile projection E2E **1 passed**; Shop/PostGIS E2E **1 passed**. BarberProfileAggregate is keyed by deterministic barber_id; its transactional profile/audit projection enforces mandatory account ownership. Recovery is synchronous replay-on-access, not a background worker. |
| B2.1 shop foundation | Implemented on PR #25 branch | Shop aggregate/events, normalized PostGIS projection, application service and authenticated shop/branch routes. Projection replay, shop-create idempotency and branch projection checks were user-verified at code HEAD `8fbae02`: regular Cargo tests 107 passed / 0 failed / 1 ignored; dedicated PostgreSQL/PostGIS E2E 1 passed / 0 failed. |
| B2.2 membership lifecycle | Implemented and locally verified on PR #25 branch | At HEAD `ff0e8daf86dc89742a9f40d7b6bef64941072011`, the user ran `cargo fmt`, then `cargo test`: **122 passed, 0 failed, 1 ignored**; the dedicated PostgreSQL/PostGIS E2E `shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records`: **1 passed, 0 failed**. Coverage includes join requests, shop invitations, manager grants, membership termination/voluntary leave, the active roster, two-party ownership transfer, and atomic cancellation of a pending transfer when the proposed owner leaves or is terminated. |
| B2 shop publication/visibility/closure | Implemented and locally verified | User-reported full suite: **127 passed, 0 failed, 2 ignored**; dedicated Shop/PostgreSQL/PostGIS E2E: **1 passed**. Covers private publication, visibility independence, reversible closure and closed-shop guards. |
| B2 barber-to-branch assignments | Implemented and locally verified on PR #25 branch | Full `cargo test`: **132 passed, 0 failed, 2 ignored** at parent HEAD `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`; after a test-only audit-count correction, dedicated Shop/PostgreSQL/PostGIS E2E: **1 passed, 0 failed** at HEAD `72b0251a57ce4670816737b632e1da03950106c7`. Covers assignment lifecycle, branch deactivation, membership-exit cleanup, history reads and transactional projection. |
| B2 local mobile service areas | Resolver, shared PostGIS catalogue/relation, BarberProfile selection and owner-scoped API are locally verified | Authenticated owner-scoped GET/PUT; PUT accepts OSM way/relation identities, resolves and validates polygons server-side, replaces the complete selection and permits an empty array to clear. DTO/auth tests are included. The dedicated BarberProfile/PostgreSQL E2E passed; latest full suite: **153 passed, 0 failed, 4 ignored**. |
| Shop tenant context and multi-shop switching | Not implemented; proposed B2 backend-finalization work | The current session supports only `CLIENT`/`BARBER` workspaces. Finalize the selected-shop context contract and complete any missing server-side tenant enforcement/tests before B2 backend acceptance. Integrate the picker/switching/navigation in the subsequent B2 frontend pass, before B3 shop/branch-scoped service workflows. See [ADR-0008](decisions/ADR-0008-shop-tenant-context-and-switching.md). |
| B2 unified shop/mobile discovery | Implemented and locally verified in PR #25 | Query combines listed barbers with published/visible shops, active branches, active memberships and assignments inside the requested radius, or selected mobile polygons covering the transient search point. Returns each barber once with every matching arrangement; mobile-only distance remains null. Dedicated PostgreSQL/PostGIS E2E: **1 passed, 0 failed**. |
| B2 lifecycle notifications | Architecture accepted; implementation not started | ADR-0009: PostgreSQL durable inbox and transactional outbox, Redis Pub/Sub for live fan-out, authenticated Axum SSE for foreground delivery, and FCM/APNs for background delivery. Android/iOS streaming and remote-push integration require platform proofs before release. |
| B2 non-owner account deletion | Not implemented; product behavior specified | Must terminate non-owner memberships, end branch assignments, cancel pending relationships, retain/audit historical records, anonymize personal references and notify remaining owners/managers. Owner deletion remains blocked pending ownership resolution. |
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
- The user verified this slice: **127 passed / 0 failed / 2 ignored**; Shop/PostgreSQL/PostGIS E2E **1 passed**. Public discovery filtering is now enforced by the unified shop/mobile query described above.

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
- Branch assignments, owner-scoped mobile-service areas and unified shop/mobile discovery are implemented and locally verified. Remaining B2 backend work is notification delivery for committed lifecycle transitions, non-owner account-deletion integration, and selected-shop tenant-context/server-side authorization finalization under ADR-0008. Map UI and Stadia integration belong to the frontend pass after B2 backend acceptance.

## Notification delivery — implementation audit (2026-12-23)

At code/test HEAD `5049c55e25bdb5559c2dc7e5a7cced967cd1f4c6`, no notification persistence, REST inbox, server-side WebSocket/SSE route, device-token registry or remote-push sender was found. The existing `client/src/transport/websocket.ts` is a standalone legacy client pointed at `ws://127.0.0.1:8080/ws`; it sends no bearer credential and the current Axum router has no matching route. The Redis module currently implements refresh-session management, not Pub/Sub messaging.

[ADR-0009](decisions/ADR-0009-notification-delivery-and-realtime.md) records a proposed architecture only. The recommendation separates durable inbox/outbox state (PostgreSQL), live cross-instance fan-out (Redis Pub/Sub), foreground server-to-client updates (authenticated Axum SSE), and background/terminated mobile delivery (FCM/APNs). No notification transport has been implemented or accepted yet.

## Geographic and map architecture

- Barberaus is designed for worldwide availability. The Algeria-only Nominatim development extract is a local storage/compute constraint, not a product limitation.
- Nominatim/OSM is the current geocoding source. The mobile-area model remains country-neutral and should use canonical application PostGIS geometry where required.
- Map renderer: MapLibre GL JS in the Vue/Tauri WebView. Initial hosted vector-tile provider target: Stadia Maps, replaceable by configuration.
- Stadia source zoom, provisional camera overzoom, client-local cache, no server tile proxy/cache, no prefetch/offline packs, attribution, credentials and credit alerts are recorded in ADR-0001.
- Android/iOS WebView WebGL2 verification and a production-safe credential strategy remain outstanding.

## Current execution state

Latest user-reported B2 verification on code/test HEAD `5049c55e25bdb5559c2dc7e5a7cced967cd1f4c6`: `cargo fmt --check` clean; `cargo test --no-run` passed; full `cargo test` **153 passed, 0 failed, 4 ignored**; unified discovery PostgreSQL/PostGIS E2E **1 passed, 0 failed** when run separately. Client production build from `client/`: **passed**. The database E2E initially timed out because the running PostgreSQL container had no published host port; recreating only the Postgres service applied the already-declared `127.0.0.1:${POSTGRES_PORT:-5432}:5432` mapping, after which the test passed. PR #25 remains draft and unmerged.

## Verification and working rules

- Earlier B2.1 baseline at `8fbae02`: **107 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**.
- Latest user-reported full-suite verification before the shop lifecycle slice: `cargo test` **122 passed, 0 failed, 1 ignored**; dedicated BarberProfile and Shop/PostGIS E2Es each **1 passed**. This verifies the event-sourced BarberProfile correction together with the prior shop membership/manager/ownership work.
- The formatting-only commit `f733cd6` is pushed on top of the verified implementation and test-cleanup changes.
- Verified mobile-area API and discovery: owner-scoped `GET`/`PUT /api/v1/me/barber-profile/mobile-service-areas` lists/replaces/clears the complete mobile-area selection and validates selected OSM boundaries server-side. The focused mobile-service tests, BarberProfile/PostgreSQL E2E and full suite were previously verified; latest default suite on `5049c55` reports **153 passed, 0 failed, 4 ignored**. Unified shop/mobile discovery is now implemented and its dedicated ignored PostgreSQL/PostGIS E2E passed separately (**1 passed, 0 failed**). Barber-to-branch assignment lifecycle, migration, projections and expanded E2E are user-verified.
- Agreed sequence: complete B2 backend APIs, lifecycle rules, persistence and tests; then integrate B2 workflows in the frontend (including MapLibre/Stadia); then start B3 service catalogue work.
- Shop tenant context and multi-shop switching are not implemented. ADR-0008 records the proposed architecture and places its contract design plus server-side tenant-authorization finalization in B2 backend close-out, before backend acceptance. The selected-shop picker and switching UX belong to the subsequent B2 frontend integration pass; do not defer tenant isolation until after B3 or B5.
- Agreed sequence: complete all B2 backend APIs, lifecycle rules, persistence and tests; then integrate the B2 workflows in the frontend (including MapLibre/Stadia); then start B3 service catalogue work.
- The earlier reported run emitted two compiler warnings. The user deferred their review; they do not block this implementation pass.
- Branch-assignment verification: full `cargo test` **132 passed, 0 failed, 2 ignored** at `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`; targeted PostgreSQL/PostGIS E2E **1 passed, 0 failed** at corrected HEAD `72b0251a57ce4670816737b632e1da03950106c7`. The full suite preceded a test-only assertion correction; the E2E was rerun on the corrected HEAD.
- Do not add GitHub Actions workflows; local verification is preferred.
- Report implementation and verification separately.
- No PR is merged without explicit product-owner approval.
