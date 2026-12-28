# Barberaus

A worldwide grooming-discovery platform where clients build a profile around the haircut they want and discover barbers. The customer app uses Vue 3, TypeScript and Tauri 2 for Android/iOS; the backend uses Rust, Axum, PostgreSQL and PostGIS.

> **Development status:** The customer app on §main§ includes authentication, onboarding, persisted client profile/preferences, location-based barber discovery, follows, and English/French/Arabic localization with RTL support. The active B2 backend branch adds shop and branch lifecycle, memberships, manager permissions, assignments, mobile service areas, unified discovery, and notification inbox APIs. B2 is still under development: tenant-context/cross-tenant authorization finalization, non-owner account deletion, notification delivery, and frontend integration remain. Booking is not implemented. See [Current status](#current-status).

## Contents

- [Overview](#overview)

- [Current status](#current-status)

- [Architecture](#architecture)

- [Key engineering decisions](#key-engineering-decisions)

- [Technology stack](#technology-stack)

- [Repository structure](#repository-structure)

- [Getting started](#getting-started)

- [Testing](#testing)

- [Known issues](#known-issues)

- [Roadmap](#roadmap)

- [Documentation](#documentation)

## Overview

Clients usually explain a haircut with words or reference photos, then search separately for a barber who offers it. Barberaus combines both steps: a client creates a profile, collects haircut inspiration, sets a search area, and discovers barbers.

- **Intended users:** clients, barbers and shops.

- **Customer app:** Android/iOS client account, onboarding, profile, discovery and follow workflows.

- **Active backend milestone:** B2 shop, branch, membership, manager, assignment and mobile-service-area workflows. Its frontend integration follows backend acceptance.

- **Not yet delivered:** a complete marketplace, service catalogue, availability engine or booking platform.

## Current status

| Capability | Status | Details |
|---|---|---|
| Registration and authentication | Integrated | Signup, login and email verification use the Rust API. Passwords are hashed with Argon2. |
| Email verification | Integrated, with a UI gap | Verification and resend endpoints exist. The client still needs a resend-code control. |
| Session management | Integrated | Short-lived JWT access tokens and Redis-backed refresh sessions support login, refresh and logout. |
| Client profile and avatar | Integrated | Profile restoration and signed Cloudinary avatar upload/update are connected. |
| Haircut-style preferences | Integrated | The database-backed inspiration catalogue resolves selected examples to persisted semantic preference tags. |
| Location | Integrated, transient | GPS reverse lookup and manual Nominatim search require explicit confirmation. The client search point is request-scoped and is not saved to the profile. |
| Barber discovery and follows | Integrated on `main`; expanded in B2 | The base client discovery/follow flow is on `main`. PR #25 adds unified shop-branch and mobile-area eligibility with a dedicated PostgreSQL/PostGIS E2E. Real results depend on eligible listed barber profiles and valid work arrangements. |
| Client home and profile overview | Implemented | Authenticated Home / Discover / Profile navigation, profile overview, empty feed state and barber-capability entry point are available. Community publishing remains future work. |
| Localization | Implemented on `main` | English, French and Arabic are supported, with persisted locale selection and RTL/LTR direction handling. |
| B2 shops and branches | Implemented on PR #25 branch; not yet accepted | Shop lifecycle, branches, publication/visibility/closure and PostGIS-backed branch locations are implemented. |
| B2 memberships and permissions | Implemented on PR #25 branch; not yet accepted | Join requests, invitations, manager grants, membership termination/leave, roster, ownership transfer and branch assignments are implemented. |
| B2 mobile service areas and unified discovery | Implemented and locally verified on PR #25 branch | Owner-scoped area selection uses validated OSM administrative polygons. Unified discovery combines shop-branch and mobile-area arrangements. |
| B2 notifications | Inbox/outbox foundation and HTTP inbox endpoints implemented on PR #25 branch | Durable PostgreSQL records and authenticated inbox endpoints are added. The latest API increment still needs local verification; delivery worker, Redis Pub/Sub, SSE and FCM/APNs remain outstanding. |
| Tenant context and cross-company authorization | Outstanding B2 backend work | Selected-shop context and complete server-side cross-tenant authorization/tests must be finalized before B2 backend acceptance. |
| Booking and appointments | Not implemented | B5 follows B2 frontend integration, B3 services and B4 availability/schedules. |

The current B2 implementation is tracked in [PR #25](https://github.com/ELHouGC/barberaus/pull/25). Its backend status must not be confused with a completed, production-accepted multi-tenant marketplace.

## Architecture

```mermaid
flowchart LR
   U[Client] --> V[Vue 3 and TypeScript app]
   V -->|JSON API and access token| A[Axum API]
   V -->|request signed upload parameters| A
   A -->|create scoped signature| C[Cloudinary]
   V -->|direct signed image upload| C
   V -->|save avatar URL and crop metadata| A
   A -->|credentials and verification records| P[(PostgreSQL)]
   A -->|CQRS events and projections| P
   A -->|refresh sessions and token blacklist| R[(Redis)]
   A -->|production verification email| E[Resend]
   A -.->|development verification email| D[Console output]
   V -->|camera, gallery, mobile location| N[Tauri native plugins]
   V -->|confirmed point and radius| A
   A -->|PostGIS ST_DWithin query| P
```

The API is layered: HTTP handlers call application services, which coordinate domain commands and persistence or provider adapters. CQRS event streams and JSONB read views share PostgreSQL. Redis holds refresh-session metadata and access-token blacklist entries.

### Avatar upload flow

The image bytes never pass through the API. The API only signs the upload and verifies the result.

```mermaid
sequenceDiagram
   participant App as Vue client
   participant API as Axum API
   participant CDN as Cloudinary
   App->>App: Capture or pick image, crop
   App->>API: Request signed upload parameters (access token)
   API->>API: Scope signature to a user-specific folder
   API-->>App: Signature, folder, timestamp
   App->>CDN: Upload image directly with signature
   CDN-->>App: Image URL
   App->>API: Save URL and crop metadata
   API->>API: Verify the URL belongs to this user's folder
   API-->>App: Profile updated
```


## Key engineering decisions

| Decision | Reason | Trade-off |
|---|---|---|
| Direct, signed uploads to Cloudinary | Keeps image traffic off the API and limits what a client can write. | Ownership must be checked server-side after upload, which the API does. |
| Short-lived JWT plus Redis refresh sessions | Access tokens stay stateless. Refresh sessions can be revoked, and a blacklist covers logout. | Adds Redis as a required dependency. |
| Argon2 password hashing, hashed and expiring verification codes | No plaintext secrets at rest. | Slightly higher login cost. |
| Event-sourced client profile (`cqrs-es`) with JSONB projections | Full history of profile changes, with a read model shaped for the UI. | Projection logic is the most complex part of the backend. The one failing test is in this layer (see [Known issues](#known-issues)). |
| Fetch in the browser, Tauri HTTP plugin in the native shell | Same API client on web and native. | Two transports to keep behaviour-compatible. |

## Technology stack

| Responsibility | Technologies |
|---|---|
| Backend HTTP and async runtime | Rust (2024 edition), Axum 0.8, Tokio |
| Application and domain | Application services, domain aggregates, `async-trait`, `thiserror`, explicit DTO and domain validation |
| Persistence | PostgreSQL with PostGIS, SQLx 0.8, `cqrs-es` 0.5, `postgres-es` 0.5 |
| Session infrastructure | Redis (`deadpool-redis`), `jsonwebtoken`, Argon2 |
| Client | Vue 3, TypeScript, Pinia, Vue Router, Vue I18n |
| Forms and styling | vee-validate, Yup, Tailwind CSS 4 (Vite plugin) |
| Desktop and mobile shell | Tauri 2 with dialog, filesystem, HTTP, camera, and geolocation plugins |
| External services | Cloudinary (signed uploads), Resend (production email) |

Nominatim is included in the root Docker Compose stack and is configured with an Algeria OpenStreetMap development extract. Its HTTP API is exposed at `http://localhost:8081` and is used for authenticated reverse and text-based place resolution. The Algeria-only extract is a local development constraint, not a product restriction: Barberaus is designed for worldwide availability. The selected client search point is transient and is not persisted.

## Repository structure

```text
.
├── .git-blame-ignore-revs
├── README.md
├── client/
│   ├── README.md                       # Frontend and Tauri client guide
│   ├── package.json                   # Vue, TypeScript, and Vite scripts and dependencies
│   ├── vite.config.ts
│   ├── public/                         # Static assets
│   ├── src/
│   │   ├── components/
│   │   │   ├── auth/
│   │   │   ├── layout/
│   │   │   └── onboarding/
│   │   ├── composables/
│   │   │   └── discovery/
│   │   ├── data/                       # Static reference catalogs
│   │   ├── i18n/
│   │   │   └── locales/
│   │   ├── router/
│   │   ├── stores/                     # Pinia state
│   │   ├── transport/                  # API client and request handling
│   │   ├── types/
│   │   ├── utils/
│   │   ├── views/
│   │   │   ├── auth/
│   │   │   ├── barber/
│   │   │   └── client/
│   │   ├── App.vue
│   │   ├── main.ts
│   │   └── style.css
│   ├── src-tauri/                      # Tauri app configuration and native shell
│   │   ├── capabilities/               # Plugin permissions
│   │   ├── gen/android/                # Android project
│   │   ├── icons/
│   │   ├── schemas/
│   │   └── src/
│   └── tauri-plugin-location-settings/ # Local Android/iOS location-settings plugin
│       ├── android/
│       ├── ios/
│       ├── permissions/
│       ├── src/
│       └── guest-js/
├── postman/
│   ├── Barberaus API.postman_collection.json
│   └── Barberaus Auth.postman_environment.json
└── server/
    ├── README.md                       # Backend architecture and API guide
    ├── .env.example                    # Backend and Compose environment template
    ├── docker-compose.yml              # PostGIS, Redis, and Nominatim infrastructure
    ├── Cargo.toml
    ├── migrations/                     # Ordered PostgreSQL schema and index migrations
    └── src/
        ├── application/
        │   ├── ports/
        │   ├── segas/
        │   └── services/
        ├── domain/
        │   ├── appointment/
        │   ├── shop/
        │   ├── user/
        │   └── views/
        ├── infrastructure/
        │   ├── nominatim/
        │   │   └── .env.example        # Nominatim import and runtime configuration
        │   ├── persistence/
        │   └── redis/
        ├── projections/
        │   ├── custom_queries/
        │   ├── sagas/
        │   └── view_repo/
        ├── transport/
        │   ├── dto/
        │   ├── http/
        │   ├── middlewares/
        │   └── ws/
        ├── config.rs
        ├── cqrs.rs
        ├── state.rs
        └── main.rs
```

## Getting started

### Prerequisites

- Docker Engine with Docker Compose v2 (Docker Desktop includes both on Windows and macOS)

- Rust toolchain that supports the 2024 edition

- Node.js and npm

- Cloudinary credentials (required for server startup and avatar upload)

- A Resend API key when `ENV=production`

- Native targets: the relevant Tauri toolchain. Android needs the Android SDK; iOS needs macOS and Xcode.

### Infrastructure

[`server/docker-compose.yml`](server/docker-compose.yml) starts the infrastructure used by the project:

- **PostGIS:** the application PostgreSQL database.
- **Redis:** refresh-session and token-blacklist infrastructure.
- **Nominatim:** a separate geocoding service configured to download and import the Algeria OpenStreetMap dataset. It runs its own PostgreSQL instance and uses a volume separate from the application database.

The default host endpoints are:

| Service | Endpoint |
|---|---|
| PostGIS | `localhost:5432` |
| Redis | `127.0.0.1:6379` |
| Nominatim HTTP API | `http://localhost:8081` |

The first Nominatim startup downloads and imports the configured Algeria dataset. This initial import can take considerable time and requires sufficient disk space and memory. Wait for the import to finish before relying on the Nominatim API. You can inspect startup output with `docker compose --project-directory . -f server/docker-compose.yml --env-file server/.env logs -f nominatim`.


### Backend

1. Create the backend environment file from its template:

   ```sh
   cp server/.env.example server/.env
   ```
   On PowerShell:
   ```powershell
   Copy-Item server/.env.example server/.env
   ```
   Set the variables below. Keep the actual `.env` file out of version control.
   | Variable | Notes |
   |---|---|
   | `ENV` | `development` or `production` |
   | `JWT_SECRET` | At least 32 bytes |
   | `DATABASE_URL` | PostgreSQL connection string; use the PostGIS host port configured below |
   | `REDIS_URL` | Redis connection string; use the Redis host port configured below |
   | `POSTGRES_DB` | Required by Docker Compose; application database name |
   | `POSTGRES_USER` | Required by Docker Compose; application database user |
   | `POSTGRES_PASSWORD` | Required by Docker Compose; application database password |
   | `POSTGRES_PORT` | Optional host port; defaults to `5432` |
   | `REDIS_PORT` | Optional host port; defaults to `6379` |
   | `FROM_EMAIL` | Required in both environments |
   | Cloudinary variables | Required in both environments |
   | `RESEND_API_KEY` | Required only when `ENV=production` |
   Ensure `POSTGRES_DB`, `POSTGRES_USER`, and `POSTGRES_PASSWORD` are included in the committed `server/.env.example`; Compose requires them when starting a fresh installation. `DATABASE_URL` must use the same database name, username, and password. When the backend runs directly on the host as described below, connect through `localhost` and the configured host port.
2. Create the Nominatim environment file from its template:
   ```sh
   cp server/src/infrastructure/nominatim/.env.example server/src/infrastructure/nominatim/.env
   ```
   On PowerShell:
   ```powershell
   Copy-Item server/src/infrastructure/nominatim/.env.example server/src/infrastructure/nominatim/.env
   ```
   Replace `NOMINATIM_PASSWORD` with a strong password. Keep this actual `.env` file out of version control.
   | Variable | Purpose |
   |---|---|
   | `NOMINATIM_PASSWORD` | Password for Nominatim's bundled PostgreSQL instance; replace the template value |
   | `PBF_URL` | Algeria OpenStreetMap PBF dataset downloaded for the initial import |
   | `REPLICATION_URL` | Source URL for Algeria OSM updates |
   | `IMPORT_STYLE` | Import profile; the template uses `address` |
   | `IMPORT_WIKIPEDIA` | Whether to import Wikipedia data; the template uses `false` |
   | `THREADS` | Number of import threads; the template uses `2` |
   | `GUNICORN_WORKERS` | Nominatim API worker count; the template uses `1` |
   | `WARMUP_ON_STARTUP` | Whether to warm up the API on startup; the template uses `false` |
   | `UPDATE_MODE` | Replication mode; the template uses `none` |
   | `POSTGRES_SHARED_BUFFERS` | Memory allocated to PostgreSQL shared buffers |
   | `POSTGRES_MAINTENANCE_WORK_MEM` | Memory available to maintenance operations |
   | `POSTGRES_AUTOVACUUM_WORK_MEM` | Memory available to autovacuum operations |
   | `POSTGRES_WORK_MEM` | Memory available to query operations |
   | `POSTGRES_EFFECTIVE_CACHE_SIZE` | PostgreSQL planner's estimate of available cache |
   | `POSTGRES_MAX_CONNECTIONS` | Maximum PostgreSQL connections |
   The template's `UPDATE_MODE=none` disables automatic OSM replication updates. The dataset is imported for the initial setup, but it will not automatically stay current unless replication is configured.
3. From the repository root, start the infrastructure:
   ```sh
   docker compose --project-directory . -f server/docker-compose.yml --env-file server/.env up -d
   ```
   The Compose file reads the PostGIS and Redis settings from `server/.env`. It passes the Nominatim-specific `.env` file directly to the Nominatim container. The Nominatim database is separate from the application's PostGIS database.
4. Wait for PostgreSQL and Redis to become ready. The initial Nominatim dataset import can take considerably longer; inspect it with `docker compose --project-directory . -f server/docker-compose.yml --env-file server/.env logs -f nominatim` and wait for initialization to finish before relying on its API.
5. Apply every file in `server/migrations/` in filename order with a PostgreSQL client. The server does **not** run migrations at startup.
6. Start the API:
   ```sh
   cd server
   cargo run
   ```

The API listens on port `8080`. Check it with `GET /health`. In development, verification codes are printed to the console instead of being emailed.

### Client
```sh
cd client
npm install
npm run dev        # Vite dev server on port 5173
```

The client reads `VITE_API_BASE_URL` when it is set. Without it, development uses a built-in desktop URL, or a fixed development-network URL on Android. The production fallback is a placeholder and must not be used as a real deployment URL.
```sh
npm run build                # type-check and create the production bundle
npm run tauri android dev    # Tauri development app (Android)
```

A native build depends on the platform toolchain, and a successful native build has not been established by this repository's documentation.

## Testing

Backend checks:

```powershell
cd server
cargo test
```

The PostgreSQL/PostGIS E2E tests marked `ignored` require separate empty, disposable test databases and must be run explicitly; see [server/README.md](server/README.md#testing).

Client production build:

```powershell
cd client
npm run build
```

GitHub Actions may be used for repeatable build and test checks. This repository is public, so standard GitHub-hosted runner usage is free and unlimited. Local device verification is still required for native Android/iOS behavior.

## Known issues

- **B2 tenant context:** selected-shop context and complete server-side cross-tenant authorization/tests are not finished. Do not treat PR #25 as a completed tenant-isolation implementation.
- **B2 notifications:** the durable inbox/outbox foundation and authenticated inbox APIs are present on PR #25. The leased delivery worker, Redis Pub/Sub, authenticated SSE and FCM/APNs delivery remain outstanding.
- **Account deletion:** non-owner account-deletion integration and retained-history/anonymization workflows remain B2 backend work. Owner deletion remains blocked until ownership is resolved.
- **Platform verification:** Android/iOS native behavior must be recorded per platform/device; a check on one platform does not prove the other.
- **Email verification UX:** the resend endpoint exists, but the client does not yet expose a resend-code control.
- **Database migrations:** migrations are applied explicitly; there is no automatic migration runner at server startup.

## Roadmap

The agreed delivery order is:

1. **Complete B2 backend:** verify the latest notification inbox API increment; implement outbox delivery, Redis Pub/Sub, SSE and FCM/APNs; complete non-owner account deletion; finalize selected-shop context and cross-tenant authorization/tests.
2. **B2 frontend integration:** selected-shop picker/switching, shop and branch management, mobile-area management, unified discovery and MapLibre/Stadia branch-location UX.
3. **B3:** service catalogue and barber-owned service management.
4. **B4:** availability and schedules.
5. **B5:** booking and reservation lifecycle.

Payments, cancellations, reviews, analytics, Backoffice and community sharing remain later scope.

## Documentation

- [Backend architecture and API guide](server/README.md)

- [Frontend and Tauri client guide](client/README.md)

- [Project documentation and Codex operating guide](docs/README.md)


- API collection: `postman/`
