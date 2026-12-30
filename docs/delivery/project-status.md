# Barberaus — Project Status

**Snapshot date:** 2026-12-30  
**Main HEAD after integration:** `9a2dbd5122ffb12cb69e65273474df660a17aba6` (Arabic localization and RTL PR #26 merged)  
**Merged implementation PRs:** #17–#23 and #26  
**Merged documentation PR:** #24  
**Current implementation branch:** `feat/b2-shop-domain-foundation`  
**B2 review PR:** [#25 — Shop foundation, membership and lifecycle workflows](https://github.com/ELHouGC/barberaus/pull/25), open and unmerged  
**Latest user-reported notification verification:** commit `583d6e52568bfd89a05c4c83b3d8eafc34dcd18b`; `cargo fmt --all` and `cargo test --no-run` completed; full `cargo test` reported **182 passed, 0 failed, 6 ignored** (188 discovered); explicit live Redis reconnect test **1 passed, 0 failed**. Six ignored tests, including database-backed cases, are not claimed as passing.  
**Latest notification increment:** process-local account/workspace fan-out, authenticated SSE, Redis-reconnect resync signaling and live reconnect behavior were locally verified at `583d6e5`. The unused UUID import cleanup is complete; the only reported compiler warning is for the ADR-0008 access-error variants. Local-first verification remains the product-owner preference; no GitHub Actions workflow is retained.  
**Latest B2 account-deletion verification:** at user-reported code commit `5503f03bce668bd0e3cacd7bcfa5e702b4ad7247`, full `cargo test -- --quiet` passed (**182 passed, 0 failed, 10 ignored; 192 discovered**) and `cargo test account_deletion -- --ignored --nocapture` passed (**4 passed, 0 failed**). The run emitted only the existing dead-code warning for the reserved ADR-0008 access-error variants. `cargo fmt --check` and a standalone `cargo test --no-run` were not reported for this commit.  
**Accepted notification architecture:** ADR-0009 — PostgreSQL durable inbox/outbox, Redis Pub/Sub, authenticated Axum SSE foreground delivery and FCM/APNs background delivery.  
**Remaining B2 backend work:** locally verify the new ADR-0008 workspace guard and PostgreSQL/PostGIS tenant-isolation E2E, complete the remaining route/read/write authorization audit, then accept the ADR. Android/iOS streaming-fetch, cancellation, reconnect and REST catch-up remain separate notification release gates; device registration and FCM/APNs remain later delivery work.  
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
| Shop tenant context and multi-shop switching | Initial `BARBER` workspace enforcement implemented on PR #25; tenant-isolation audit and local verification pending | All 40 shop handlers now require `BarberAuthContext`; the extractor rejects `CLIENT` sessions with 403 after `require_auth` has authenticated the request. Selected `shop_id` remains request-scoped and is not a JWT/Redis claim. Three unit tests and one ignored PostgreSQL/PostGIS E2E cover workspace rejection, cross-shop role/resource isolation (including foreign membership, branch and assignment IDs), manager revocation and per-shop assignment reads. Run local verification and finish the complete read/write audit before accepting ADR-0008. Frontend picker/switching/navigation remains in the B2 frontend pass, before B3. |
| B2 unified shop/mobile discovery | Implemented and locally verified in PR #25 | Query combines listed barbers with published/visible shops, active branches, active memberships and assignments inside the requested radius, or selected mobile polygons covering the transient search point. Returns each barber once with every matching arrangement; mobile-only distance remains null. Dedicated PostgreSQL/PostGIS E2E: **1 passed, 0 failed**. |
| B2 lifecycle notifications | Durable inbox/outbox, authenticated REST API, dedicated channel worker, Redis Pub/Sub publisher/subscriber, recipient/workspace fan-out and authenticated SSE implemented on PR #25 | Per-process hub isolates streams by account and CLIENT/BARBER workspace. SSE emits ready, notification-ID-only and resync events; access-token expiry/revocation closes streams. The live Redis disconnect/reconnect test was locally verified at `583d6e5` (1 passed); that result predates the account-deletion commit. No GitHub Actions workflow is retained. Android/iOS streaming proof and FCM/APNs remain future gates. |
| B2 non-owner account deletion | Implemented and locally verified at `5503f03` | Resumable `DELETE /api/v1/me/account`; active memberships leave through the Shop aggregate, pending join requests are withdrawn, pending invitations are declined, and existing lifecycle notifications reach remaining owners/managers. History is retained/pseudonymized and avatar cleanup is queued. Shop-owner deletion remains blocked until ownership is transferred. Full suite: **182 passed, 0 failed, 10 ignored**; account-deletion PostgreSQL/PostGIS + Redis E2Es: **4 passed, 0 failed** (user-reported). |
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
- Branch assignments, owner-scoped mobile-service areas, unified shop/mobile discovery, lifecycle notifications and non-owner account deletion are implemented on PR #25. Remaining B2 backend work is selected-shop tenant-context and server-side cross-tenant authorization finalization under ADR-0008. Native Android/iOS SSE verification remains a separate release gate. Map UI and Stadia integration belong to the frontend pass after B2 backend acceptance.

## Notification delivery — implementation status (2026-12-30)

ADR-0009 is accepted. PostgreSQL remains the source of truth; Redis Pub/Sub and SSE provide only foreground wake-up/fan-out.

**Implemented on PR #25:**
- PostgreSQL durable inbox and per-channel transactional outbox. Shop-projection notification creation and outbox insertion share the source projection/audit transaction.
- Authenticated REST inbox: cursor-paginated listing, unread count and mark-read, all scoped from the authenticated account and CLIENT/BARBER workspace.
- Channel-specific leased realtime worker with bounded retry, Redis Pub/Sub publisher and dedicated subscriber connection per API process.
- Strict wake-up validation, bounded reconnect backoff and graceful shutdown.
- Process-local fan-out keyed by recipient account and workspace, with bounded per-recipient broadcast and final-subscriber cleanup.
- Authenticated `GET /api/v1/me/notifications/stream`: `ready`, ID-only `notification`, and `resync` events. A Redis reconnect or local queue lag requests REST inbox resynchronization; streams expire with the JWT and periodically check token revocation (fail-closed).

**Verification boundary:** the product owner reported 179 passed / 0 failed / 5 ignored at `a931833a2e719eb20f71b795e7c0e3fafe4659c3`; that run predates the current SSE/fan-out work. The live Redis reconnect test was later verified locally at `583d6e5` (1 passed). No GitHub Actions workflow is retained; the product owner reports verification locally. The live test kills all Pub/Sub connections on `TEST_REDIS_URL`, so it must use an isolated disposable Redis 7.4+ instance only.

**Remaining delivery work:** prove authenticated streaming-fetch, cancellation, reconnect and REST catch-up on Android and iOS; implement device registration and the dedicated FCM/APNs worker. The old standalone client WebSocket prototype is not the active notification transport and has no matching server route.

## Geographic and map architecture

- Barberaus is designed for worldwide availability. The Algeria-only Nominatim development extract is a local storage/compute constraint, not a product limitation.
- Nominatim/OSM is the current geocoding source. The mobile-area model remains country-neutral and should use canonical application PostGIS geometry where required.
- Map renderer: MapLibre GL JS in the Vue/Tauri WebView. Initial hosted vector-tile provider target: Stadia Maps, replaceable by configuration.
- Stadia source zoom, provisional camera overzoom, client-local cache, no server tile proxy/cache, no prefetch/offline packs, attribution, credentials and credit alerts are recorded in ADR-0001.
- Android/iOS WebView WebGL2 verification and a production-safe credential strategy remain outstanding.

## Current execution state (2026-12-30)

PR #26 (Arabic localization and RTL support) is merged into `main` at `9a2dbd5122ffb12cb69e65273474df660a17aba6`. The B2 branch is tracked by open PR #25.

The B2 branch includes shop/branch lifecycle, membership and manager workflows, ownership transfer, branch assignments, barber-selected mobile service areas, unified shop/mobile discovery, durable notification inbox/outbox, the dedicated realtime worker and Redis subscriber, authenticated SSE, per-process account/workspace fan-out, and the resumable non-owner account-deletion workflow. A live Redis reconnect integration test is present. No GitHub Actions workflow is retained, per the product owner's local-first preference.

The earlier notification verification at `583d6e5` reported **182 passed, 0 failed, 6 ignored**, plus the explicit live Redis reconnect test **1 passed**; those results predate account deletion. The account-deletion increment was subsequently verified by the user at `5503f03`: full suite **182 passed, 0 failed, 10 ignored**, and all four account-deletion E2Es **4 passed, 0 failed**. Remaining B2 backend work is ADR-0008 tenant-context/cross-tenant authorization finalization. Native Android/iOS streaming proof is still required before enabling SSE in the customer app. The agreed sequence remains B2 backend acceptance → B2 frontend integration → B3.

## Verification and working rules

- Earlier B2.1 baseline at `8fbae02`: **107 passed, 0 failed, 1 ignored**; dedicated PostgreSQL/PostGIS E2E **1 passed, 0 failed**.
- Latest user-reported full-suite verification before the shop lifecycle slice: `cargo test` **122 passed, 0 failed, 1 ignored**; dedicated BarberProfile and Shop/PostGIS E2Es each **1 passed**. This verifies the event-sourced BarberProfile correction together with the prior shop membership/manager/ownership work.
- The formatting-only commit `f733cd6` is pushed on top of the verified implementation and test-cleanup changes.
- Verified mobile-area API and discovery: owner-scoped `GET`/`PUT /api/v1/me/barber-profile/mobile-service-areas` lists/replaces/clears the complete mobile-area selection and validates selected OSM boundaries server-side. The focused mobile-service tests, BarberProfile/PostgreSQL E2E and full suite were previously verified; latest default suite on `5049c55` reports **153 passed, 0 failed, 4 ignored**. Unified shop/mobile discovery is now implemented and its dedicated ignored PostgreSQL/PostGIS E2E passed separately (**1 passed, 0 failed**). Barber-to-branch assignment lifecycle, migration, projections and expanded E2E are user-verified.
- Agreed sequence: complete B2 backend APIs, lifecycle rules, persistence and tests; then integrate B2 workflows in the frontend (including MapLibre/Stadia); then start B3 service catalogue work.
- Shop tenant context and multi-shop switching are not implemented. ADR-0008 records the proposed architecture and places its contract design plus server-side tenant-authorization finalization in B2 backend close-out, before backend acceptance. The selected-shop picker and switching UX belong to the subsequent B2 frontend integration pass; do not defer tenant isolation until after B3 or B5.
- Agreed sequence: complete all B2 backend APIs, lifecycle rules, persistence and tests; then integrate the B2 workflows in the frontend (including MapLibre/Stadia); then start B3 service catalogue work.
- Notification verification on `583d6e5` exposed an unused top-level `uuid::Uuid` import, removed in the cleanup commit; the unused ADR-0008 access-error variants remain intentionally deferred.
- Branch-assignment verification: full `cargo test` **132 passed, 0 failed, 2 ignored** at `03c451e768e57706e8ac3dbbbfbd50c0ad8c55ad`; targeted PostgreSQL/PostGIS E2E **1 passed, 0 failed** at corrected HEAD `72b0251a57ce4670816737b632e1da03950106c7`. The full suite preceded a test-only assertion correction; the E2E was rerun on the corrected HEAD.
- Follow the product owner's local-first verification preference. Do not add GitHub Actions workflows unless explicitly requested. Keep device verification local and report exact tested commits.
- Report implementation and verification separately.
- No PR is merged without explicit product-owner approval.
