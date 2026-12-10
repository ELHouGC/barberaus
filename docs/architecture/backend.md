# Backend Architecture

## Stack

- Rust 2024 edition.
- Axum 0.8 and Tokio.
- SQLx 0.8 with PostgreSQL.
- cqrs-es and postgres-es.
- Redis via deadpool-redis.
- Argon2, JWT, Serde, Chrono, UUID, and typed error handling.
- Resend adapter for production email.

## Layering

### Transport — server/src/transport/

Owns routers, HTTP handlers, middleware, extractors, DTOs, cookies, and response/error mapping. The authenticated `GET /api/v1/me/profile` endpoint reads the current user's client-profile view; ownership comes from `AuthContext`, never a request-supplied user ID.

### Application — server/src/application/

Coordinates use cases and depends on ports for infrastructure concerns. Current examples include auth and client-profile application services, email-verification service, password-hashing service, and Cloudinary signing service.

### Domain — server/src/domain/

Contains account/client-profile aggregates, commands, events/value objects and domain errors. Appointment/shop directories exist but do not yet represent complete connected product workflows.

### Infrastructure — server/src/infrastructure/

Contains PostgreSQL repositories, Redis session management, Argon2, JWT, email sender, and Nominatim-related code.

### Projections — server/src/projections/

Contains read-view repositories, query helpers, and saga/projection behavior.

## Backend change rules

- Do not move business rules into handlers.
- Keep external dependencies behind ports/adapters when consistent with existing design.
- Use authenticated context to determine the current user.
- Preserve event and projection semantics.
- Migrations are explicit SQL files and currently applied manually.
- Add route/application/domain tests appropriate to the behavior.
- Keep error responses consistent with the current problem-details conventions.

## Relevant source entry points

- server/src/main.rs
- server/src/state.rs
- server/src/cqrs.rs
- server/src/application/
- server/src/domain/
- server/src/transport/http/router/
- server/src/projections/
