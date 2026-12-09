# System Architecture Overview

## Current system

Barberaus currently consists of:
- A Rust/Axum HTTP API.
- A Vue 3/TypeScript client hosted in a Tauri 2 shell.
- PostgreSQL/PostGIS for relational data, event storage, and read projections.
- Redis for refresh-session and token-revocation state.
- Cloudinary for signed direct avatar uploads.
- Resend for production verification email.
- Tauri plugins for native device capabilities.

## Logical request path

    Android / iOS Tauri client
              |
              | JSON API + access token + refresh credential
              v
        Rust / Axum transport
              |
              v
        Application services
              |
              v
        Domain aggregates / commands / events
              |
        +-----+-------------------+
        |                         |
        v                         v
    PostgreSQL event store    Infrastructure adapters
        |                         |
        v                         +--> Redis sessions
    JSONB read projections        +--> Cloudinary signatures
                                  +--> Resend email

    Tauri native capabilities:
    camera / gallery / geolocation / platform location settings

## Architectural boundaries

- Client platform concerns stay in the client/native integration layer.
- HTTP details stay in transport.
- Use-case orchestration stays in application services.
- Business rules stay in domain behavior.
- SQL, Redis, email, media signing, and external-service protocols stay behind ports/adapters.
- Read projections are derived from domain events; they are not a second source of truth.

## V1 boundaries

V1 ships the client application on Android and iOS. The current desktop Tauri configuration is not a V1 product commitment.

The future management system is intended for desktop and mobile. Keep server APIs and domain concepts platform-neutral where practical, but do not pre-build speculative management architecture.

## Observed implementation gaps

- Profile retrieval/restoration is incomplete.
- Style catalog and preference save are not wired end-to-end in the client.
- Discovery remains illustrative.
- Nominatim is provisioned in Compose but not called by the application API.
- CI and native platform verification are not established in the inspected repository.

See the detailed backend, frontend, database, authentication, and integration documents.
