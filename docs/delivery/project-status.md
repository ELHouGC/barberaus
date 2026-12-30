# Barberaus — Project Status

**Snapshot date:** 2026-12-30  
**Main HEAD after integration:** `9a2dbd5122ffb12cb69e65273474df660a17aba6` (Arabic localization and RTL PR #26 merged)  
**Merged implementation PRs:** #17–#23 and #26  
**Merged documentation PR:** #24  
**Current implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop foundation, membership and lifecycle workflows](https://github.com/ELHouGC/barberaus/pull/25), open and unmerged  
**Latest user-reported B2 verification:** formatting-only commit `a931833a2e719eb20f71b795e7c0e3fafe4659c3` atop subscriber implementation `ea32eaa9ae2341eba8570cac63217051f563fe82`; `cargo fmt --all -- --check` and `cargo test --no-run` passed, and full `cargo test` reported **179 passed, 0 failed, 5 ignored** (184 discovered). The five ignored tests require dedicated PostgreSQL/PostGIS `TEST_DATABASE_URL`. The remaining compiler warning is for the currently unused `AccessError::TenantContextRequired` and `MembershipNotFound` variants, reserved for ADR-0008 tenant-context work.  
**Redis Pub/Sub subscriber:** implemented and user-verified by the full local suite; live Redis disconnect/reconnect recovery still needs an operational check.  
**Accepted notification architecture:** ADR-0009 — PostgreSQL durable inbox/outbox, Redis Pub/Sub, authenticated Axum SSE foreground delivery and FCM/APNs background delivery.  
**Remaining B2 backend work:** verify the Redis subscriber and its reconnect/message-validation tests; implement authenticated SSE and per-instance client fan-out; implement non-owner account deletion; finalize selected-shop context and cross-tenant authorization/tests under ADR-0008.  
**Agreed delivery sequence:** B2 backend acceptance → B2 frontend integration → B3 services → B4 availability/schedules → B5 booking.  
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
| B2 lifecycle notifications | Durable inbox/outbox, authenticated REST API, dedicated channel worker, Redis Pub/Sub publisher and subscriber implemented on PR #25 | Subscriber uses its own connection, reconnects with bounded backoff, validates messages and participates in graceful shutdown. User-reported formatted full suite: **179 passed, 0 failed, 5 ignored**. Live Redis disconnect/reconnect test, authenticated SSE and per-instance client fan-out remain. |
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
- PR #25 remains open and unmerged pending B2 backend acceptance and explicit product-owner approval.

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

## Notification delivery — implementation status (2026-12-28)

ADR-0009 is accepted. Its architecture separates durable notification state from live and background delivery.

**Implemented on PR #25:**
- PostgreSQL durable inbox and per-channel transactional outbox migration.
- Repository operations for caller-transaction inserts, idempotency, workspace-scoped inbox reads, unread counts, mark-read and lease-protected outbox records.
- Shop projection notification creation for membership, manager, ownership-transfer and branch-assignment event families. Inbox/outbox writes are part of the same transaction as the shop projection and audit event.
- Authenticated inbox HTTP endpoints: `GET /api/v1/me/notifications`, `GET /api/v1/me/notifications/unread-count`, and `POST /api/v1/me/notifications/{notification_id}/read`. User and CLIENT/BARBER scope are derived from the authenticated session; cross-workspace IDs are non-disclosing.

**Verification boundary:** the latest notification inbox API increment has not yet been locally verified. Earlier repository-level notification E2E verification is recorded in PR #25; do not generalize that result to the latest HTTP API increment.

**Remaining delivery work:** leased outbox worker and retry scheduling, Redis Pub/Sub fan-out, authenticated Axum SSE, device registration, FCM/APNs delivery, and Android/iOS transport proofs. The old standalone client WebSocket prototype is not the active notification transport and has no matching server route.

## Geographic and map architecture

- Barberaus is designed for worldwide availability. The Algeria-only Nominatim development extract is a local storage/compute constraint, not a product limitation.
- Nominatim/OSM is the current geocoding source. The mobile-area model remains country-neutral and should use canonical application PostGIS geometry where required.
- Map renderer: MapLibre GL JS in the Vue/Tauri WebView. Initial hosted vector-tile provider target: Stadia Maps, replaceable by configuration.
- Stadia source zoom, provisional camera overzoom, client-local cache, no server tile proxy/cache, no prefetch/offline packs, attribution, credentials and credit alerts are recorded in ADR-0001.
- Android/iOS WebView WebGL2 verification and a production-safe credential strategy remain outstanding.

## Current execution state (2026-12-28)

PR #26 (Arabic localization and RTL support) is merged into `main` at `9a2dbd5122ffb12cb69e65273474df660a17aba6`. The B2 branch has been rebased onto that main commit and is tracked by open PR #25.

The B2 backend implementation includes shop/branch lifecycle, join requests and invitations, manager grants, membership termination/leave, active roster, ownership transfer, branch assignments, barber-selected mobile-service areas, unified shop/mobile discovery, and the durable notification inbox/outbox foundation plus authenticated inbox APIs.

The broad user-reported Cargo/build verification in the header predates the latest notification inbox HTTP API increment. Verify that increment locally before treating it as accepted. The next backend tasks remain outbox delivery, non-owner account deletion, and final selected-shop tenant-context/cross-tenant authorization work. The agreed sequence remains B2 backend acceptance → B2 frontend integration → B3.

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
- Use GitHub Actions when focused automation materially improves build/test confidence. Standard GitHub-hosted runners are free and unlimited for this public repository; larger runners are billable. Keep local/device verification for native behavior and report exact tested commits.
- Report implementation and verification separately.
- No PR is merged without explicit product-owner approval.
