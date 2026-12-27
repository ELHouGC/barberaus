# ADR-0009 — Durable notifications and real-time delivery

- **Status:** Accepted — approved by the product owner on 2026-12-23
- **Date:** 2026-12-23
- **Decision owners:** Product owner / engineering
- **Scope:** B2 membership, manager, ownership-transfer, branch-assignment and account-deletion notifications, with strict CLIENT/BARBER workspace isolation
- **Related:** ADR-0003, ADR-0008

## Context

B2 requires account-scoped notifications after committed shop lifecycle transitions. The system needs to preserve notifications when a recipient is offline, update the active application promptly, and eventually reach a mobile device when the application is backgrounded or terminated.

A source-code audit of branch `feat/b2-shop-domain-foundation` at code/test HEAD `5049c55e25bdb5559c2dc7e5a7cced967cd1f4c6` found no notification inbox table, notification API, server-side notification stream, device-token registration or remote-push sender.

The existing `client/src/transport/websocket.ts` is not a usable notification contract: it hardcodes `ws://127.0.0.1:8080/ws`, sends no bearer credential, and the Axum router in `server/src/main.rs` does not expose a matching `/ws` route. Redis is currently integrated for refresh-session metadata and token blacklisting; the Redis infrastructure module exports only session management. The existing recovery and avatar-cleanup workers are not notification workers.

The client API transport already reads the current access token and sends it as a Bearer Authorization header. In Tauri it uses `@tauri-apps/plugin-http`'s `fetch`.

## Decision

Adopt separate but coordinated mechanisms for durable storage, reliable dispatch, foreground real-time delivery, multi-instance fan-out and background mobile delivery. They are complementary parts of one notification architecture.

### 0. Workspace ownership and isolation

- A notification belongs to one authenticated account and exactly one broad workspace: `CLIENT` or `BARBER`. The inbox is never shared between workspaces, even when the account has both client and barber capabilities.
- All B2 shop notifications—including membership, manager, ownership-transfer, branch-assignment and account-deletion notifications—belong to `BARBER`.
- Client-domain notifications belong to `CLIENT`.
- Listing, unread counts, mark-read operations and SSE subscriptions are scoped using the workspace validated from the authenticated session. The client must not choose or override that scope as an authorization input.
- Push payloads carry the workspace only to route the user into the correct application context. The payload is not an authorization credential; the app still fetches the notification through the authenticated API.
- Do not introduce a shared/global `ACCOUNT` inbox scope without a separate product decision.


### 1. Durable in-app inbox — PostgreSQL

- Add a user-scoped notifications table with a stable notification ID, recipient account ID, notification type, minimal structured payload, source-event identity, creation timestamp and nullable read timestamp.
- Enforce idempotency on the originating domain event, recipient, workspace and notification type so replaying a projection cannot create duplicate notifications or collapse two workspace inboxes.
- Expose authenticated REST operations for listing notifications (cursor pagination), unread count and marking a notification read.
- Resolve the recipient from the committed domain transition and authenticated account model. Never accept a recipient identity from an untrusted client request.
- Treat PostgreSQL as the source of truth. A live event or push payload is only a signal to refresh this durable inbox.

### 2. Reliable creation and dispatch — transactional outbox

- Create the notification record and its outbox row in the same relational projection transaction that successfully applies the relevant shop transition and audit update.
- Do not emit from a command handler before the transition/projection has committed. A failed projection must not notify anyone.
- Make notification/outbox insertion idempotent by source event, recipient, workspace and notification type. This is important because the existing CQRS projection recovery is retry-on-access. Realtime and push dispatch intents are independent outbox channels.
- A worker claims pending outbox rows with leases, retries transient failures and marks successful dispatch. It publishes only the notification identity and recipient routing data, not sensitive notification content.

### 3. Foreground real-time channel — Server-Sent Events (SSE)

- Add an authenticated Axum SSE endpoint, for example `GET /api/v1/me/notifications/stream`.
- SSE is a one-way server-to-client stream, which matches notification delivery. The current server uses Axum 0.8, which provides `axum::response::sse::Sse`, events and keep-alive support.
- Use an authenticated streaming `fetch` request so the client can send the existing Bearer Authorization header. Do not put access tokens in query strings. The native Tauri HTTP transport's incremental response-body behavior must be proven on Android and iOS before shipping this endpoint.
- Include notification IDs as event IDs. On reconnect, the client re-synchronizes through the REST inbox using a cursor/last-seen ID; the database remains authoritative even if a stream disconnects or an event is missed.
- The client handles reconnect/backoff, access-token refresh/expiry and application foreground/background lifecycle. User actions such as mark-read remain ordinary REST commands.

### 4. Multi-instance live fan-out — Redis Pub/Sub

- The outbox worker publishes a small wake-up message to Redis Pub/Sub after the notification transaction commits.
- Each API instance subscribes and forwards the event only to its own connected SSE clients for the specified recipient.
- Redis Pub/Sub is deliberately ephemeral and is not the durable queue. If a subscriber is disconnected, the notification remains in PostgreSQL and the next inbox sync recovers it.
- Redis is already part of the deployment. This adds a use for Redis messaging without moving notification history or correctness into Redis.

### 5. Background or terminated mobile app — remote push

- SSE covers an active foreground connection; it cannot be relied upon while the mobile app is suspended or terminated.
- Use a remote-push channel for background or terminated apps: FCM for Android and APNs for iOS (direct APNs or FCM's APNs integration, selected during native integration), with per-installation device tokens stored and revocable on the backend.
- Push payloads should contain only a notification ID/type and minimal display text. The app fetches the authoritative notification from Barberaus after opening.
- Validate Tauri v2 Android and iOS integration before selecting a plugin or native bridge. The official Tauri notification plugin documents local/system notification display; do not assume that it supplies remote push transport by itself.
- Keep push dispatch behind the same outbox/retry boundary. Failure or delay in push delivery must not erase the in-app inbox item.

## Alternatives considered

1. **WebSockets for all notifications.** Not selected for this use case. Notifications are server-to-client only; SSE is a simpler HTTP streaming contract. Reconsider WebSockets for a future genuinely bidirectional feature such as chat, presence or collaborative editing. The existing standalone websocket client is not a server implementation.
2. **Polling only.** A viable fallback for inbox synchronization, but it is not the primary foreground real-time channel. REST polling remains useful as reconnect recovery and a low-frequency fallback.
3. **Redis Pub/Sub as the notification store/queue.** Rejected as the source of truth because Pub/Sub does not retain messages for disconnected consumers. PostgreSQL plus the transactional outbox preserves the notification and dispatch intent.
4. **Remote push as the only channel.** Rejected because the app needs a durable inbox and foreground updates regardless of platform push permissions, token state or delivery timing.

## Consequences and implementation gates

- PostgreSQL owns notification history and read state; the outbox owns reliable dispatch intent; Redis Pub/Sub owns only live fan-out; SSE owns foreground delivery; FCM/APNs own native background delivery.
- Add tests proving notifications are written only for committed transitions, replay does not duplicate rows, recipients are correctly scoped, and outbox retries are safe.
- Add tests for reconnect and inbox catch-up, expired credentials, disconnected subscribers and multiple API instances.
- Before shipping SSE on the native clients, run a streaming-fetch proof on Android and iOS through the Tauri HTTP plugin, including bearer authentication, cancellation, reconnect and catch-up behavior. If the plugin cannot provide incremental streaming, keep the accepted delivery architecture and select an authenticated transport adapter for the affected platform.
- Before shipping remote push, prove Android and iOS device-token registration, rotation/revocation, foreground handling, background delivery, notification tap routing and provider credential handling.
- B2.4 includes membership, manager, ownership-transfer, branch-assignment and non-owner account-deletion event families. Recipient rules for membership, manager, ownership-transfer and branch-assignment transitions are now specified and integrated in the Shop projection. Non-owner account-deletion recipients remain part of the account-deletion implementation gate.

## Implementation status (2026-12-27)

The first persistence-foundation increment is present on `feat/b2-shop-domain-foundation`:

- PostgreSQL migration for the workspace-scoped `notifications` inbox and per-channel `notification_outbox`.
- Application ports for inbox reads, unread counts, mark-read and leased outbox processing.
- PostgreSQL repository with caller-owned transaction insertion, source-event idempotency, independent realtime/push outbox rows, workspace-scoped reads, and lease-token-protected claims/acknowledgements/retries.
- Ignored PostgreSQL E2E coverage for workspace separation, cross-account isolation, replay idempotency, transaction rollback and expired-lease reclamation.

The persistence foundation is now wired into the Shop event projection for the agreed B2 recipient policies:

- Join-request submission creates BARBER inbox items for the shop owner and active managers; approval/rejection notifies the applicant.
- A barber invitation notifies the invitee; acceptance/decline notifies the original inviter resolved from the retained membership row.
- Primary membership termination notifies the removed member, while voluntary leave notifies the remaining owner and active managers. Automatically cancelled/revoked related grants and proposals do not create secondary notifications.
- Manager invitation notifies the invitee; acceptance/decline notifies the original grantor; cancellation/revocation notifies the affected manager.
- Ownership proposal notifies the proposed owner; acceptance/rejection notifies the previous owner; withdrawal notifies the proposed owner.
- Branch-assignment request/withdrawal notifies the owner and active managers; approval/rejection notifies the affected barber; voluntary end notifies the owner and active managers; shop removal and branch-deactivation cancellation notify the affected barber.
- Actor self-notifications are suppressed. Cascade cleanup during membership termination emits only the primary membership notification, not secondary assignment/grant/transfer notices.
- Recipient resolution and notification/outbox insertion run inside the same PostgreSQL transaction as the Shop projection and audit row.
- The Shop projection E2E asserts recipients across these event families and checks the related cascade/self-notification rules. User-reported local verification on 2026-12-27: `cargo fmt --check`, `cargo test --no-run`, full `cargo test` (**153 passed, 0 failed, 5 ignored**), the dedicated Shop projection PostgreSQL/PostGIS E2E (**1 passed**) and the dedicated notification repository PostgreSQL E2E (**1 passed**).

The authenticated inbox HTTP API has now been added (local verification pending):

- `GET /api/v1/me/notifications` lists the active workspace inbox using stable cursor pagination (default 20, maximum 100 per page).
- `GET /api/v1/me/notifications/unread-count` returns the active workspace unread count.
- `POST /api/v1/me/notifications/{notification_id}/read` marks only an item belonging to the authenticated account and active workspace as read. A cross-account/workspace ID is returned as the same 404 as a missing item.
- All routes use the existing bearer-token middleware and derive both account ID and CLIENT/BARBER workspace from `AuthContext`; no recipient or workspace selector is accepted from the request.
- DTO validation, page-boundary tests, application-service pagination/scope tests and an unauthenticated-route test have been added.

Still outstanding are non-owner account-deletion notifications, the leased outbox worker, Redis Pub/Sub, authenticated SSE, device registration and remote push.

## Evidence and references

- [Axum 0.8 SSE response](https://docs.rs/axum/0.8/axum/response/sse/index.html)
- [Tauri v2 HTTP plugin](https://v2.tauri.app/reference/javascript/http/)
- [Tauri v2 notification plugin](https://v2.tauri.app/plugin/notification/)
- [Firebase Cloud Messaging overview](https://firebase.google.com/docs/cloud-messaging)
- [FCM on Apple platforms](https://firebase.google.com/docs/cloud-messaging/ios/receive-messages)
- Repository baseline: `server/src/main.rs`, `server/src/infrastructure/redis/mod.rs`, `client/src/transport/http.ts`, `client/src/transport/websocket.ts`.
