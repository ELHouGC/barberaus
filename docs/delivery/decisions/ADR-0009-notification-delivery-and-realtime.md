# ADR-0009 — Durable notifications and real-time delivery

- **Status:** Accepted — approved by the product owner on 2026-12-23; delivery-worker topology refined on 2026-12-30
- **Date:** 2026-12-23 (refinement: 2026-12-30)
- **Decision owners:** Product owner / engineering
- **Scope:** B2 membership, manager, ownership-transfer, branch-assignment and account-deletion notifications, with strict CLIENT/BARBER workspace isolation
- **Related:** ADR-0003, ADR-0008

## Context

B2 requires account-scoped notifications after committed shop lifecycle transitions. The system needs to preserve notifications when a recipient is offline, update the active application promptly, and eventually reach a mobile device when the application is backgrounded or terminated.

A source-code audit of branch `feat/b2-shop-domain-foundation` found no notification inbox table, notification API, server-side notification stream, device-token registration or remote-push sender at the time of the original decision.

The existing `client/src/transport/websocket.ts` is not a usable notification contract: it hardcodes `ws://127.0.0.1:8080/ws`, sends no bearer credential, and the Axum router does not expose a matching `/ws` route. Redis is already integrated for refresh-session metadata and token blacklisting. The existing verification-recovery and avatar-cleanup workers are not notification workers.

## Decision

Adopt separate but coordinated mechanisms for durable storage, reliable dispatch, foreground real-time delivery, multi-instance fan-out and background mobile delivery. These are complementary parts of one notification architecture.

### 0. Workspace ownership and isolation

- A notification belongs to one authenticated account and exactly one broad workspace: `CLIENT` or `BARBER`. The inbox is never shared between workspaces, even when the account has both client and barber capabilities.
- All B2 shop notifications—including membership, manager, ownership-transfer, branch-assignment and account-deletion notifications—belong to `BARBER`.
- Client-domain notifications belong to `CLIENT`.
- Listing, unread counts, mark-read operations and SSE subscriptions are scoped using the workspace validated from the authenticated session. The client must not choose or override that scope as an authorization input.
- Push payloads carry the workspace only to route the user into the correct application context. The payload is not an authorization credential; the app still fetches the notification through the authenticated API.
- Do not introduce a shared/global `ACCOUNT` inbox scope without a separate product decision.

### 1. Durable in-app inbox — PostgreSQL

- PostgreSQL is the source of truth for notification history and read state.
- Inbox rows are unique by source event, recipient, workspace and notification type.
- Authenticated REST operations provide cursor-paginated listing, unread count and mark-read.
- Recipients are resolved from committed domain transitions. A client request never supplies the notification recipient identity.

### 2. Reliable creation and dispatch — transactional outbox

- Insert the notification and its outbox delivery intent in the same PostgreSQL transaction as the source projection and audit update.
- Do not emit from a command handler before the transition/projection commits.
- Keep one outbox row per notification and delivery channel. Each channel has independent status, attempt count, availability time and lease.
- Delivery is at-least-once. A worker may successfully dispatch and then lose its lease before acknowledgement; dispatchers and downstream consumers must therefore tolerate duplicates.
- Claim jobs with channel-filtered `FOR UPDATE SKIP LOCKED` queries and lease tokens. A realtime worker must never claim push jobs, and a push worker must never claim realtime jobs.

### 3. Dedicated delivery workers — one per method

- Use a dedicated worker loop for each delivery method, rather than one worker that multiplexes all methods.
- Workers share the same Rust codebase and PostgreSQL outbox table; they have channel-specific dispatchers, claims, retry schedules and worker loops.
- Initially, workers may run as separate Tokio tasks in the same API process. This gives logical queue/retry isolation, but not full process or resource isolation because tasks share the runtime and process. Deploy workers as separate processes when stronger resource/failure isolation or independent scaling is required.
- Each worker owns only its channel. A provider failure or backpressure in one method must not consume the other method's queue; shared-process resource exhaustion remains a reason to separate deployments later.
- Use bounded exponential retry backoff and lease expiry recovery. Retry exhaustion/dead-letter policy remains a separate operational decision; do not silently discard jobs.
- Do not create outbox rows for a delivery method until its dispatcher is implemented and enabled. In particular, push rows remain disabled until FCM/APNs registration and dispatch are ready. This prevents a stale pending push backlog.

### 4. Foreground real-time channel — Redis Pub/Sub and SSE

- The realtime worker publishes a small wake-up message to Redis Pub/Sub after the notification transaction commits. The message contains notification ID, recipient ID and workspace scope, not sensitive notification content.
- Redis Pub/Sub is ephemeral and at-most-once. A successful publish with zero subscribers is not a delivery failure; the durable inbox remains available through REST.
- Each API instance subscribes using a dedicated Redis Pub/Sub connection and forwards validated wake-ups to its own process-local hub. Hub channels are keyed by both recipient account ID and authenticated CLIENT/BARBER workspace; unrelated streams receive nothing.
- The authenticated Axum endpoint is `GET /api/v1/me/notifications/stream` and is protected by the existing `require_auth` middleware. Account and workspace are derived only from the authenticated session; request parameters cannot select either.
- The stream begins with a `ready` event instructing the client to synchronize the durable inbox. Subsequent `notification` events contain only a notification ID. A `resync` event is sent when a local broadcast receiver lags or when the Redis subscriber reconnects after an outage. PostgreSQL REST pagination is the recovery source; SSE/Redis are not replay logs.
- Streams end at access-token expiry and re-check the access-token blacklist every 30 seconds. The Redis revocation check is bounded to five seconds and fails closed: if the session cannot be verified, the stream closes.
- Use authenticated streaming `fetch` so the client can send its existing Bearer Authorization header. Never put access tokens in query strings.
- The Tauri native HTTP transport's incremental response-body behavior must be proven on Android and iOS before shipping SSE. If it cannot stream incrementally, use an authenticated transport adapter.
- SSE event IDs and REST inbox cursor synchronization provide reconnect recovery. PostgreSQL remains authoritative even when Redis messages are missed.

### 5. Background or terminated mobile app — FCM/APNs

- SSE covers an active foreground connection; it cannot be relied upon while the mobile app is suspended or terminated.
- Use FCM for Android and APNs for iOS (direct APNs or FCM's APNs integration, selected during native integration), with per-installation device tokens stored and revocable on the backend.
- Push payloads should contain only a notification identity/type and minimal display text. The app fetches the authoritative notification from Barberaus after opening.
- Validate Tauri v2 Android and iOS integration before selecting a plugin or native bridge. Do not assume the local/system notification plugin supplies remote push transport.
- Push gets its own dedicated worker and retry lifecycle. It is not enabled until device registration, provider credentials and delivery are implemented.

## Alternatives considered

1. **One worker routing all channels.** Rejected after review. It couples independent delivery methods operationally and allows one slow or failing provider to consume shared worker capacity. Dedicated channel workers provide isolation while retaining one shared outbox and codebase.
2. **WebSockets for all notifications.** Not selected. Notifications are server-to-client only; SSE is a simpler HTTP streaming contract. Reconsider WebSockets for a future genuinely bidirectional feature such as chat or presence. The existing standalone websocket client is not a server implementation.
3. **Polling only.** Retained as inbox synchronization/recovery and a fallback, not the primary foreground real-time channel.
4. **Redis Pub/Sub as the notification store/queue.** Rejected as the source of truth because Pub/Sub does not retain messages for disconnected consumers. PostgreSQL plus the transactional outbox preserves notification and dispatch intent.
5. **Remote push as the only channel.** Rejected because the app needs a durable inbox and foreground updates regardless of platform push permissions, token state or delivery timing.

## Consequences and implementation gates

- PostgreSQL owns notification history and read state; the outbox owns reliable dispatch intent; dedicated workers own channel delivery; Redis Pub/Sub owns only live fan-out; SSE owns foreground delivery; FCM/APNs own native background delivery.
- Test that channel-specific claims cannot cross channels, replay does not duplicate inbox/outbox rows, leases recover safely, stale tokens cannot acknowledge jobs, and retry schedules are bounded.
- Test reconnect and inbox catch-up, expired credentials, disconnected subscribers and multiple API instances.
- Before shipping SSE on native clients, prove streaming-fetch on Android and iOS, including bearer authentication, cancellation, reconnect and catch-up behavior.
- Before shipping remote push, prove device-token registration, rotation/revocation, foreground handling, background delivery, notification tap routing and provider credential handling on both platforms.
- B2.4 includes membership, manager, ownership-transfer, branch-assignment and non-owner account-deletion relationship transitions. Account deletion reuses the Shop aggregate's existing termination, invitation-decline and join-request-withdrawal events rather than creating a separate account-deleted notification family. The Shop projection notifies remaining owners/active managers for voluntary departure and withdrawn join requests; invitation declines continue to notify the original inviter.

## Implementation status (2026-12-30)

### Implemented

- PostgreSQL migration for the workspace-scoped `notifications` inbox and per-channel `notification_outbox`.
- Application ports for inbox reads, unread counts, mark-read and leased outbox processing.
- PostgreSQL repository with caller-owned transaction insertion, source-event idempotency, workspace-scoped reads, lease-token-protected claims/acknowledgements/retries and channel-filtered claims.
- Shop projection integration for the agreed B2 recipient policies:
  - Join-request submission notifies the shop owner and active managers; approval/rejection notifies the applicant.
  - Barber invitations notify the invitee; acceptance/decline notifies the original inviter.
  - Primary membership termination notifies the removed member; voluntary leave notifies the remaining owner and active managers.
  - A barber withdrawing a pending join request notifies the shop owner and active managers; account deletion uses this same transition.
  - Manager invitation notifies the invitee; acceptance/decline notifies the original grantor; cancellation/revocation notifies the affected manager.
  - Ownership proposals notify the proposed owner; acceptance/rejection notifies the previous owner; withdrawal notifies the proposed owner.
  - Branch-assignment request/withdrawal notifies the owner and active managers; approval/rejection notifies the affected barber; voluntary end notifies the owner and active managers; shop removal and branch-deactivation cancellation notify the affected barber.
  - Actor self-notifications are suppressed. Membership cascade cleanup emits only the primary membership notification.
  - Recipient resolution and inbox/outbox insertion share the transaction with the Shop projection and audit row.
- Authenticated inbox REST API:
  - `GET /api/v1/me/notifications` — stable cursor pagination, default 20, maximum 100.
  - `GET /api/v1/me/notifications/unread-count`.
  - `POST /api/v1/me/notifications/{notification_id}/read`.
  - All routes derive account and CLIENT/BARBER workspace from the authenticated session. Cross-account/workspace IDs return the same 404 as missing items.
- A channel-specific leased outbox worker with bounded exponential retry and lease-token-protected acknowledgement.
- Shared graceful-shutdown helper used by verification-recovery, avatar-cleanup and notification workers. Ctrl-C and Unix SIGTERM trigger Axum graceful shutdown and broadcast a watch-channel signal; worker poll waits are interrupted, and an in-flight claimed job is allowed to complete.
- Main awaits all three worker tasks for up to 10 seconds before aborting a stuck task. If aborted during a claimed operation, the outbox lease allows recovery after expiry.
- Three unit tests cover pre-signalled shutdown, interrupting an idle poll delay and closed shutdown channels.
- A Redis Pub/Sub realtime dispatcher that publishes only notification ID, recipient ID and workspace scope. A publish with no subscribers is accepted; clients recover from the PostgreSQL inbox.
- A Redis Pub/Sub subscriber for every API instance. It opens its own async Pub/Sub connection via the Redis client instead of borrowing a connection from the command pool. Connection setup, subscription and stream failures trigger reconnects with bounded exponential backoff (1–30 seconds); shutdown interrupts connection attempts and retry waits.
- The subscriber validates the exact configured channel, a 512-byte payload ceiling, strict JSON fields, valid non-nil notification/recipient UUIDs and the CLIENT/BARBER workspace enum. Invalid messages are logged without payload contents and discarded. Valid wake-ups are routed only to local streams matching the recipient account and workspace.
- The process-local hub uses bounded broadcast channels and removes recipient channels after the final stream disconnects. If a receiver falls behind its bounded queue, SSE emits `resync` instead of attempting an in-memory replay.
- Authenticated `GET /api/v1/me/notifications/stream` emits `ready`, notification-ID-only `notification`, and `resync` events. It periodically rechecks revocation and closes at JWT expiry or if Redis revocation cannot be checked.
- On Redis subscriber reconnection, the process signals all of its active local streams to resynchronize from the REST inbox, covering wake-ups missed while the Pub/Sub connection was down.
- Realtime outbox jobs are currently created. Push job creation remains disabled until FCM/APNs delivery is ready.

### User-reported verification evidence

At local branch HEAD `9d2fa09cf61b9a167890974cdb2aa21785924635` (before the Redis subscriber increment), the product owner reported on 2026-12-30:
- `cargo fmt --all -- --check`: completed without reported formatting differences.
- Full `cargo test`: **168 passed, 0 failed, 5 ignored** (173 discovered).
- The five ignored tests require dedicated PostgreSQL/PostGIS configuration through `TEST_DATABASE_URL`; they were not part of this run.
- One compiler warning remained; the full diagnostic was not included in the output.

After the subscriber increment and formatting-only push, the product owner reported on 2026-12-30 that `cargo fmt --all -- --check`, `cargo test --no-run` and the full `cargo test` passed. The suite reported **179 passed, 0 failed, 5 ignored** (184 discovered) at formatted implementation commit `a931833a2e719eb20f71b795e7c0e3fafe4659c3`. The five ignored tests require a dedicated PostgreSQL/PostGIS `TEST_DATABASE_URL`. The remaining compiler warning is the unused `AccessError::TenantContextRequired` and `AccessError::MembershipNotFound` variants, which are reserved for the tenant-context work under ADR-0008.

On 2026-12-30, the product owner reported the following results against the dedicated-worker revision:
- Full `cargo test`: **164 passed, 0 failed, 5 ignored** (169 tests discovered).
- Dedicated notification repository PostgreSQL E2E, `notification_inbox_is_idempotent_workspace_scoped_and_outbox_leased`: **1 passed**.
- The E2E verifies transactional rollback, workspace/account isolation, source-event idempotency, realtime-only outbox creation, channel-specific claiming, lease expiry/reclamation and stale-lease acknowledgement rejection.
- The full test output shows the notification worker's retry-backoff unit test passing.

The dedicated channel-worker implementation passed the reported full suite and its focused PostgreSQL E2E before the subsequent graceful-shutdown changes. The shutdown helper adds three tests, but the graceful-shutdown changes themselves have not yet been locally compiled or tested. The five other ignored DB E2E tests still require a dedicated `TEST_DATABASE_URL`; this run does not claim they passed. A separate `cargo fmt --check` result was not included in the verification report.

### Verification and remaining gates

- The live integration test `reconnects_after_redis_terminates_the_pubsub_connection` establishes a real Redis Pub/Sub subscription, publishes a wake-up, terminates the Pub/Sub connection with `CLIENT KILL TYPE PUBSUB`, waits for resubscription, checks the resync event, then proves a second wake-up reaches the local stream.
- The test is ignored by the default suite and runs explicitly with `TEST_REDIS_URL` pointing to an isolated, disposable Redis 7.4+ instance: `cargo test reconnects_after_redis_terminates_the_pubsub_connection -- --ignored --nocapture` from `server/`. The command kills every Pub/Sub connection on that Redis instance; never aim it at shared development or production Redis.
- The product owner chose local-first verification; no GitHub Actions workflow is retained on this branch.
- On 2026-12-30, the product owner locally verified the SSE/fan-out increment at `583d6e52568bfd89a05c4c83b3d8eafc34dcd18b`: `cargo fmt --all` and `cargo test --no-run` completed; full `cargo test` reported **182 passed, 0 failed, 6 ignored** (188 discovered); the explicit live Redis reconnect test reported **1 passed, 0 failed**. The six ignored tests are not claimed as passing; PostgreSQL/PostGIS E2Es still require `TEST_DATABASE_URL`.
- That run reported an unused top-level `uuid::Uuid` import and the existing unused `AccessError::TenantContextRequired` / `MembershipNotFound` variants. The UUID import was removed in cleanup commit `cfdf507`; the access variants remain reserved for ADR-0008 tenant-context work.
- Android/iOS authenticated streaming-fetch proof, including cancellation, reconnect and REST catch-up, remains a release gate. Device registration and the dedicated FCM/APNs push worker also remain outstanding.
- Device registration and dedicated FCM/APNs push worker.
- Non-owner account deletion reuses Shop lifecycle notifications; its PostgreSQL/Redis integration tests are tracked in [ADR-0010](ADR-0010-account-deletion-and-retained-history.md).
- ADR-0008 selected-shop tenant context and cross-tenant authorization tests.
- Frontend notification stream integration.


### Account-deletion implementation note (2026-12-30)

The current PR #25 head implements the account-deletion workflow and the Shop projection's `shop_join_request_withdrawn` notification. This increment has not yet been locally verified. See [ADR-0010](ADR-0010-account-deletion-and-retained-history.md) for the proposed lifecycle, retention assumptions and focused local verification command.
