# Barberaus Server

The Rust API behind Barberaus. It handles account authentication, client and barber profiles, haircut preferences, Nominatim place resolution, PostGIS barber discovery, and the B2 shop-management backend using Rust/Axum, PostgreSQL, SQLx and CQRS/event-sourced aggregates.

**B2 status — [PR #25](https://github.com/ELHouGC/barberaus/pull/25) is open and unmerged.** The branch implements shop/branch lifecycle, join requests and invitations, manager grants, membership termination/leave, ownership transfer, branch assignments, barber-selected mobile-service areas, unified shop/mobile discovery, and the durable notification inbox/outbox foundation with authenticated inbox endpoints. Remaining backend work: verify the latest inbox API increment locally, implement outbox delivery/Redis Pub/Sub/SSE/FCM/APNs, complete non-owner account deletion, and finalize selected-shop tenant context plus cross-tenant authorization/tests. B2 frontend integration follows backend acceptance; booking remains later scope.

## Contents

- [Quick start](#quick-start)
- [Configuration](#configuration)
- [Technology stack](#technology-stack)
- [Architecture](#architecture)
- [API reference](#api-reference)
- [Authentication and sessions](#authentication-and-sessions)
- [Workflows](#workflows)
- [Database and persistence](#database-and-persistence)
- [External integrations](#external-integrations)
- [Testing](#testing)
- [Known limitations](#known-limitations)

## Quick start

1. From the repository root, create `server/.env` and `server/src/infrastructure/nominatim/.env` from their `.env.example` templates. Configure the required values, including a strong `NOMINATIM_PASSWORD`; see the root [Getting started](../README.md#getting-started) guide.
2. Start PostGIS, Redis, and Nominatim from the repository root:

   ```sh
   docker compose --project-directory . -f server/docker-compose.yml --env-file server/.env up -d
   ```

   The stack creates the application database with PostGIS enabled. The first Nominatim dataset import can take considerable time.
3. Apply every SQL file in `server/migrations/` in filename order. The server does **not** run migrations at startup, and no migration command is defined in `Cargo.toml`.
4. Start the API from `server/`:

   ```sh
   cd server
   cargo run
   ```

5. Check it: `curl http://localhost:8080/health`

The API binds to `0.0.0.0:8080`. `/health` only reports that the process is up. It does not check PostgreSQL or Redis.

The Compose stack exposes the Nominatim HTTP API at `http://localhost:8081`, so it does not conflict with the API's port 8080. The location reverse and text-search endpoints call this configured service. The current imported Nominatim dataset is Algeria-only for local development. This is a capacity constraint, not product scope: Barberaus is designed for worldwide availability. Re-import suitable OSM extracts when testing additional countries and provision country coverage for each production launch.

## Configuration

The server loads `.env` from its working directory through `dotenvy`.

```dotenv
ENV=development
JWT_SECRET=<at-least-32-random-bytes>
DATABASE_URL=postgres://<user>:<password>@<host>:5432/<database>
REDIS_URL=redis://<host>:6379
FROM_EMAIL=<sender-address>
CLOUDINARY_CLOUD_NAME=<cloud-name>
CLOUDINARY_API_KEY=<api-key>
CLOUDINARY_API_SECRET=<api-secret>
# Required only when ENV=production
RESEND_API_KEY=<api-key>
```

| Variable | Required | Notes |
|---|---|---|
| `ENV` | Yes | `development` prints verification emails to the console. `production` sends them through Resend. |
| `JWT_SECRET` | Yes | At least 32 bytes. |
| `DATABASE_URL`, `REDIS_URL` | Yes | |
| `FROM_EMAIL` | Yes | Required in both environments. |
| Cloudinary variables | Yes | Read at startup. |
| `RESEND_API_KEY` | Production only | |

CORS allows the configured local web and Tauri origins in `src/main.rs`. Production origins need a deliberate configuration change before deployment.

## Technology stack

| Area | Implementation |
|---|---|
| HTTP and async runtime | Axum 0.8, Tokio |
| Middleware | `tower-http` CORS |
| Database access | SQLx 0.8 with PostgreSQL |
| Event sourcing and CQRS | `cqrs-es` 0.5, `postgres-es` 0.5 |
| Cache and session store | Redis with `deadpool-redis` |
| Authentication | `argon2`, `jsonwebtoken` |
| Validation and errors | Explicit DTO and domain validation, `thiserror`, typed application and domain errors |
| Serialization and identifiers | Serde/JSON, UUID, Chrono |
| Email | `resend-rs` in production, console adapter in development |
| Media signing | SHA-256 signature generation for Cloudinary |
| Observability | `tracing`, `tracing-subscriber` |

## Architecture

Request path: **routes → handlers → application services → domain commands and ports → infrastructure adapters**.

```text
src/
├── transport/http/        # Routers, handlers, auth middleware, extractors, cookies, error mapping
├── application/           # AuthApp, ClientProfileApp, ports, use-case services, errors
├── domain/user/           # Aggregates, commands, events
├── infrastructure/        # PostgreSQL repositories, Redis sessions, Argon2, JWT, email and active Nominatim adapter
└── cqrs.rs                # Event stores and view queries
```

### Transport

`src/transport/http/` holds the Axum routers, handlers, bearer-auth middleware, request extractors, cookie handling, and error-to-HTTP mapping. Handlers validate or extract transport data, call an application service, and serialize the response. Routes are mounted under `/api/v1`. `/health` is unprefixed.

Successful endpoints generally return `{ "success": true, "data": ... }`. Failures are `application/problem+json` with a status, code, localization key, and optional field violations. Logout is the exception (see [Known limitations](#known-limitations)).

### Application

`AuthApp` orchestrates registration, login, and verification. `ClientProfileApp` coordinates avatar signatures, avatar commands, style preferences, and an internal follow operation. Services depend on abstractions and domain types, so business logic stays out of route handlers.

### Domain and CQRS

`src/domain/user/` defines:

- `UserAccountAggregate`: registration, email verification, and enabling client or barber profiles.
- `ClientProfileAggregate`: initialization, avatar updates, style-preference additions, follows, and unfollows.
- Account and client-profile events.

`src/cqrs.rs` creates PostgreSQL event stores and generic view queries. `AccountView` projects the account and client-profile streams into identity and client-profile sections of the `account_views` JSONB table. Both streams use the authenticated account ID as their logical view key. Barber profiles are not embedded in this view; they remain normalized in `barber_profiles` and are queried by `barber_id`.

An email-verification saga listens for `EmailVerified` and initializes the client profile. It logs profile-initialization failures but does not propagate them.

The client-profile aggregate persists follow/unfollow events. Authenticated follow and unfollow routes use the stable public barber profile ID; repeated DELETE is an idempotent no-op.

### Persistence and infrastructure

- `src/infrastructure/persistence/`: PostgreSQL credential and email-verification repositories, and database error mapping.
- `src/infrastructure/redis/`: refresh-session creation, rotation, and termination.
- Also here: the Argon2 adapter, JWT helpers, and email sender adapters.

Cloudinary signing is implemented as an application service.

## API reference

All routes are under `/api/v1` unless noted. "Public" means the route is not behind the bearer-auth middleware. It does not imply rate limiting or abuse protection.

### Health

| Method and path | Auth | Behavior |
|---|---|---|
| `GET /health` (unprefixed) | Public | Plain-text health message. Does not check PostgreSQL or Redis. |

### Authentication and sessions

| Method and path | Auth | Behavior |
|---|---|---|
| `POST /auth/signup` | Public | Body: `email`, `password`, `full_name`, `date_of_birth`, `gender`. Requires a non-empty name and a past date of birth for a minimum age of 13. Inserts credentials, records a registration event, and prepares the verification email. Returns `message` and `user_id`. |
| `POST /auth/login` | Public | Body: `email`, `password`. Returns `access_token`, `token_type`, `user`, and sets an HttpOnly refresh cookie. Invalid credentials are indistinguishable by design. Unverified accounts are rejected. |
| `POST /auth/verify-email` | Public | Body: `user_id`, `code`. A valid code activates the account and opens a session, returning the same payload and cookie as login. |
| `POST /auth/resend-verification` | Public | Body: `user_id`. Uses the stored email. Does not resend while an unexpired pending code exists. The client has no control for this yet. |
| `POST /auth/session/refresh` | Refresh credential | Reads the refresh token from a cookie or the `X-Refresh-Token` header, rotates it, and returns a new access token and cookie. |
| `POST /auth/session/logout` | Bearer token and refresh credential | Blacklists the access token, deletes the Redis refresh entry, and clears the cookie. |

### Shops, branches and memberships (B2 backend)

All shop routes require bearer authentication. `POST /api/v1/me/shops` also requires an `Idempotency-Key` header containing a UUID. Generate this UUID once per logical create request and reuse it for every retry. The key is scoped to the authenticated owner; the server derives stable shop, owner-membership, first-branch and first-location IDs from it. Reusing the same key with a different create payload returns `409 IDEMPOTENCY_KEY_REUSED`.

| Method and path | Behavior |
|---|---|
| `GET /api/v1/me/shops` | Lists shops where the account has active membership. |
| `POST /api/v1/me/shops` | Creates a private draft shop and its first explicitly confirmed branch. Requires `Idempotency-Key: <uuid>`. |
| `POST /api/v1/me/shops/{shop_id}/branches` | Adds a confirmed branch. |
| `POST /api/v1/me/shops/{shop_id}/branches/{branch_id}/deactivate` | Reversibly deactivates a branch. |
| `POST /api/v1/me/shops/{shop_id}/branches/{branch_id}/reactivate` | Reactivates a branch. |

The B2 branch also implements authenticated join-request review/withdrawal, shop invitations, manager-grant invitation/acceptance/revocation, member roster/termination/leave, two-party ownership transfer, branch-assignment lifecycle, and shop publication/visibility/closure. See [PR #25](https://github.com/ELHouGC/barberaus/pull/25) for current implementation scope. Selected-shop tenant context and complete cross-tenant authorization are still outstanding.

After each shop command, the application checks the event stream against the projection. If projection dispatch failed, it attempts ordered replay before reporting success. This is retry-on-access recovery, not a background projection worker.

### Notifications (B2)

The B2 implementation provides a durable, authenticated notification inbox. The current HTTP API increment is implemented on PR #25; its latest local verification is pending.

| Method and path | Auth | Behavior |
|---|---|---|
| `GET /api/v1/me/notifications` | Bearer | Returns the authenticated user's inbox with cursor pagination (default page size 20; maximum 100). Workspace scope is derived from the authenticated session. |
| `GET /api/v1/me/notifications/unread-count` | Bearer | Returns the unread count for the authenticated user's current CLIENT/BARBER workspace. |
| `POST /api/v1/me/notifications/{notification_id}/read` | Bearer | Marks an inbox item as read. Cross-account or cross-workspace IDs return the same non-disclosing 404 as missing items. |

The PostgreSQL inbox and per-channel transactional outbox are written with the relevant shop projection and audit event. The B2 branch currently creates notifications for membership, manager, ownership-transfer and branch-assignment lifecycle events.

**Not yet implemented:** the leased outbox delivery worker/retry scheduling, Redis Pub/Sub fan-out, authenticated Axum SSE, device registration, and FCM/APNs delivery. The standalone client WebSocket prototype is not a live notification transport and has no matching server route. See [ADR-0009](../docs/delivery/decisions/ADR-0009-notification-delivery-and-realtime.md).

### Barber profile and mobile-service areas

All BarberProfile routes below require bearer authentication. The mobile-area endpoints act only on the BarberProfile owned by the authenticated account; no user ID or polygon geometry is accepted from the client.

| Method and path | Behavior |
|---|---|
| `GET /api/v1/me/barber-profile/mobile-service-areas` | Returns the authenticated barber's selected mobile/home-visit areas. An account without an owned BarberProfile receives `404 BARBER_PROFILE_NOT_FOUND`; an existing profile with no mobile offer receives an empty array. |
| `PUT /api/v1/me/barber-profile/mobile-service-areas` | Replaces the complete selection. Body: `{ "areas": [{ "osm_type": "relation", "osm_id": 12345 }] }`. Each item must identify an OSM way or relation with a resolvable administrative Polygon/MultiPolygon boundary. The server resolves geometry through configured Nominatim and validates it with PostGIS; client-supplied geometry is never trusted. Send `{ "areas": [] }` to clear the mobile offer. |

The owner-scoped mobile-area API is implemented and locally verified on the B2 branch. PUT accepts OSM way/relation identities, resolves supported administrative Polygon/MultiPolygon boundaries through Nominatim, validates geometry with PostGIS and replaces the complete selection; an empty array clears the selection. Unsupported boundaries return a `validation.unsupported_area_boundary` field violation. Configure `NOMINATIM_BASE_URL` for writes. OpenStreetMap attribution and production ODbL review remain required before launch.

### Client profile and styles

The three routes marked "Bearer" use the `require_auth` middleware.

| Method and path | Auth | Behavior |
|---|---|---|
| `GET /client/avatar/signature` | Bearer | Returns Cloudinary signature metadata for the user's avatar folder. |
| `POST /client/avatar` | Bearer | Body: `avatar_url`, `crop_coordinates` (`x`, `y`, `width`, `height`). Validates the URL against the configured Cloudinary host, cloud, and the user's folder, and checks for positive crop dimensions. Then records an avatar-update command. |
| `PUT /me/style-preferences` | Bearer | Body: `selected_style_photo_ids` (array). Resolves catalog IDs to normalized style tags. Rejects missing, duplicate, or unknown IDs. Returns the selected tags. An empty array is accepted. |
| `GET /style-photos?category={gents,ladies,all}` | Public | Returns six catalog entries for the category. `category` is required. Missing, duplicated, or unsupported values produce validation errors. |
| `GET /me/profile` | Bearer | Returns the initialized client profile, avatar metadata, selected style tags, and persisted `followed_barber_ids`. |
| `POST /me/barbers/search` | Bearer | Body: `latitude`, `longitude`, and `radius_km` (3, 5, 10, or 25). Returns listed barber profiles directly from `barber_profiles`, branch/location data from the existing PostGIS assignment tables, follower counts from client sections in `account_views`, nullable rating/availability, and PostGIS-computed distance. Client coordinates are not persisted. |
| `POST /me/barbers/{barber_id}/follow` | Bearer | Persists follow via `ClientProfileCommand::FollowBarber`; rejects self-follow and duplicate follows. |
| `DELETE /me/barbers/{barber_id}/follow` | Bearer | Persists `BarberUnfollowed` when currently followed. Repeated DELETE is a successful no-op. |

### Examples

```sh
# Sign up
curl -X POST http://localhost:8080/api/v1/auth/signup \
  -H "Content-Type: application/json" \
  -d '{
    "email": "client@example.com",
    "password": "<password>",
    "full_name": "Test Client",
    "date_of_birth": "1995-04-12",
    "gender": "<gender>"
  }'

# Verify email (in development, read the code from the server console)
curl -X POST http://localhost:8080/api/v1/auth/verify-email \
  -H "Content-Type: application/json" \
  -d '{ "user_id": "<user_id>", "code": "<six-digit-code>" }'

# Authenticated request
curl http://localhost:8080/api/v1/client/avatar/signature \
  -H "Authorization: Bearer <access_token>"

# Public catalog
curl "http://localhost:8080/api/v1/style-photos?category=all"
```

The exact formats accepted for `date_of_birth` and `gender` are defined by the signup DTO. Check them against the code before publishing these examples.

### Errors

Errors are mapped in `src/transport/http/problem.rs` and follow RFC 9457 problem details.

| Status | Meaning |
|---|---|
| 401 | Authentication failure |
| 403, 409 | Authorization or business conflict |
| 422 | Validation failure, with field pointers and localization keys |
| 503 | Dependency outage |
| 500 | Internal error |

The HTTP boundary logs mapped application errors, and some repository methods also log database failures.

Email format and password rules are stricter in the client form than in the server's `SignupRequest::validate`. Do not treat the client checks as a substitute for server-side validation.

## Authentication and sessions

1. **Passwords:** `Argon2PasswordHasher` uses generated salts. CPU-bound hashing runs in `spawn_blocking`, bounded by a semaphore. Login returns one invalid-credentials response for unknown emails and wrong passwords.
2. **Email verification:** a six-digit code is generated, and its SHA-256 digest plus a 24-hour expiry are stored in `email_verifications`. The raw code goes out through the configured email adapter. Verification checks the digest for the requested user, then marks the code consumed and activates `user_credentials` in one database transaction.
3. **Account events:** after activation, `AuthApp` dispatches `VerifyEmail` to the account aggregate. The projection marks the read view verified, and the saga initializes the client profile. This CQRS and saga work is outside the credential-update transaction.
4. **Access token:** a signed JWT with the user UUID (`sub`), token ID (`jti`), active profile label, and a 15-minute expiry. Protected requests decode it and check `jti` against the Redis blacklist.
5. **Refresh session:** Redis maps a refresh-token UUID to user and profile metadata with a seven-day TTL. The raw token is sent in an HttpOnly cookie, and the response body contains only the access token. The extractor also accepts `X-Refresh-Token` for non-browser clients.
6. **Refresh and logout:** rotation reads then deletes the old key and creates a new pair. Logout blacklists the access token until it expires and deletes the refresh key.

Redis failures during the blacklist check fail closed and surface as 503.

## Workflows

### Registration and verification

Signup hashes the password, inserts a disabled credential record, and records `RegisterUser` in the account event stream. If that command fails, the service tries to delete the credential record. It then creates a verification record and sends the email.

A mail-provider failure happens after the credential and event are persisted and does not roll them back. Successful verification activates the credential row in a transaction, dispatches the account event, and opens a Redis-backed session.

### Client profile and avatar

The verification saga initializes the client profile. The signature endpoint derives the Cloudinary destination `avatars/{user_id}`. After the client uploads directly to Cloudinary, `POST /client/avatar` checks:

- HTTPS
- the exact Cloudinary delivery host and cloud
- the image-upload path
- the owner folder
- an allowed file extension
- positive crop dimensions

Only then is an event recorded. The API stores the original image URL. Crop coordinates are metadata. The API does not perform an image transformation.

### Style catalog and preferences

The server catalog maps stable photo IDs to semantic style tags. The authenticated preferences command rejects duplicate or unknown IDs, resolves the tags, appends new preferences as a domain event, and returns the projected list. The frontend selection UI does not call this path yet.

### Barber follows

The client aggregate enforces an initialized client profile, disallows self-follow, and rejects duplicate follow events. The application service verifies the target directly in `barber_profiles`; a `barber_id` is never loaded as an account-view key. The feature branch exposes POST/DELETE follow routes; DELETE is retry-safe and idempotent. Followed IDs are returned by the client profile API and restored by the client store.

## Database and persistence

### Schema

| Table | Purpose |
|---|---|
| `user_credentials` | Identity, password hash, activation and profile flags, timestamps |
| `user_shop_memberships` | Membership and role records, unique per user and tenant |
| `email_verifications` | Code digests, expiry, consumption time, user foreign key |
| `events` | CQRS event envelopes keyed by aggregate type, ID, and sequence |
| `barber_profiles` | Canonical normalized public barber profile source, keyed by `barber_id` and optionally linked to its owning account through `user_id` |
| `account_views` | Account-scoped JSONB projection with identity and client-profile data only; `view_id` stores the account `user_id` as UUID text |

The PostGIS `locations` table is reused for physical shop-branch locations. The legacy `barber_location_assignments` table remains in the schema but is no longer used by the B2 unified shop/mobile discovery query; retire it only through a deliberate migration after auditing all consumers.

The initial migration defines a relational `refresh_tokens` table, but sessions use Redis. Do not treat that table as the live store.

### Migrations and transactions

Migrations are plain SQL in `migrations/`, ordered by filename. Apply them explicitly before starting the API.

Account activation updates `email_verifications` and `user_credentials` in one transaction. CQRS event writes and email delivery are separate operations.

## External integrations

**Cloudinary.** `CloudinaryService` reads its credentials at startup and signs the user-specific folder plus a timestamp. The client uploads directly and then submits the returned secure URL and crop metadata. The API validates the URL structure and owner path before persisting. It never proxies image bytes.

**Email.** Development uses `ConsoleEmailSender`, which prints the message to server output. Production uses `ResendEmailSender` with `RESEND_API_KEY`. Only plain-text verification emails are sent.

**Location and barber discovery.** The API resolves GPS and selected place suggestions through the configured Nominatim adapter. The B2 unified discovery query combines eligible published/public shop branches with barber-selected administrative mobile-service polygons. A barber qualifying through both paths is returned once with all matching arrangements; mobile-only distance is null. The client search point is request-scoped and is not persisted. Manual profile/branch provisioning is documented in [barber-discovery-provisioning.md](../docs/operations/barber-discovery-provisioning.md).

## Testing

The regular suite contains database-independent unit and route tests:

```powershell
cd server
cargo test
```

The PostgreSQL-backed shop projection E2E test is kept ignored in the regular suite because it requires a dedicated PostgreSQL database with PostGIS. It applies the complete migration sequence and exercises the real PostgreSQL event store and CQRS projection.

Create an **empty, disposable test database** on the PostGIS instance. Do not point this test at the development database, shared environments or production. From PowerShell:

```powershell
$env:TEST_DATABASE_URL = "postgres://postgres:postgres@localhost:5432/barberaus_shop_projection_test"
cargo test shop_cqrs_projects_shop_lifecycle_to_relational_and_postgis_records -- --ignored --nocapture
```

The test verifies shop creation, owner membership, branch lifecycle events, ordered audit rows and PostGIS coordinates. It then injects a failure at the final audit insert. The event remains committed, while the whole relational/PostGIS projection transaction rolls back. After removing the injected failure, it retries the same application-level create request with the same idempotency key; the original shop is projected and the original IDs are returned without appending another event. Repeating the request is safe, while reusing the key with a different payload returns a conflict.

The BarberProfile/PostgreSQL E2E is also ignored in the regular suite. Run it against a separate empty, disposable PostGIS database:

```powershell
$env:TEST_DATABASE_URL = "postgres://postgres:postgres@localhost:5432/barberaus_barber_profile_test"
cargo test barber_profile_cqrs_projects_onboarding_and_retains_its_event_history -- --ignored --nocapture
```

In addition to profile creation/recovery, this E2E exercises mobile-area list/replace/clear through the application service, owner scoping, reuse of shared OSM boundaries by two barber profiles, overlapping boundary coverage, idempotency and recovery after a failed mobile-area projection. It creates and removes its test identities, selected-area rows and test boundaries. Do not run it against development or production data.

Tests live next to the modules they cover. GitHub Actions is permitted for useful automated checks. This repository is public, so standard GitHub-hosted runner usage is free and unlimited; larger runners are billable and artifact/cache storage has separate limits. Local PostgreSQL/PostGIS and Android/iOS device checks remain necessary where the workflow depends on those environments.

## Known limitations

These are implementation gaps, mostly from development-stage choices. They are not production-ready session security.

| Area | Limitation | Possible fix |
|---|---|---|
| B2 tenant context | Selected-shop context and complete server-side cross-tenant authorization/tests are not finalized. Do not treat B2 as production-accepted tenant isolation. | Complete ADR-0008, audit every shop-scoped read/write, and add cross-tenant and stale-membership tests. |
| B2 notifications | Durable PostgreSQL inbox/outbox and authenticated inbox endpoints are implemented on PR #25; the latest API increment still needs local verification. Delivery worker, Redis Pub/Sub, SSE and FCM/APNs are outstanding. | Verify the API increment, then implement and test leased delivery and platform transports under ADR-0009. |
| B2 account deletion | Non-owner account-deletion integration, retained-history handling and anonymization remain outstanding. | Complete the specified lifecycle within B2 backend finalization. |

| Area | Limitation | Possible fix |
|---|---|---|
| Refresh rotation | Uses separate `GET` and `DEL`, so concurrent use of one refresh token is not consumed atomically. | Single atomic operation (for example `GETDEL`). |
| Refresh cookie | Not marked `Secure`. Creation and clearing use different `SameSite` attributes. | Set both from configuration by environment, and make them match. |
| Verification saga | Client-profile initialization failures are logged, not propagated or retried. A verified account can be left without a profile. | Idempotent retry, or initialize on demand. |
| Registration | A mail-provider failure leaves a persisted account without a delivered code. | Rely on `resend-verification`, or add an outbox. |
| Validation | Server-side email and password rules are weaker than the client's. | Enforce the same rules in `SignupRequest::validate`. |
| Logout response | Returns a plain JSON string, not the standard success envelope. | Return the envelope. |
| Health check | `/health` does not check PostgreSQL or Redis. | Add a readiness endpoint. |
| Schema | The legacy `barber_location_assignments` relation remains but is no longer used by the B2 unified shop/mobile discovery query. The initial `user_shop_memberships` table is legacy scaffolding, not the B2 membership model. | Retire legacy structures only through deliberate migrations after auditing all consumers. |
| Migrations | Applied manually. | Add a migration runner. |