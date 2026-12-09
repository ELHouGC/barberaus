# Server Instructions

Applies to server/.

## Architectural boundaries

Preserve the existing direction:

transport → application → domain / ports → infrastructure

- Transport handlers own HTTP concerns, extraction, request validation, and response mapping.
- Application services coordinate use cases.
- Domain aggregates, commands, and events own domain behavior.
- Infrastructure adapters implement persistence and external-service access.
- Keep business rules out of HTTP handlers and infrastructure adapters.
- Do not bypass the established CQRS/event-sourcing path with direct projection writes unless an approved design explicitly requires it.

## Existing stack

Rust 2024, Axum, Tokio, SQLx/PostgreSQL, Redis, cqrs-es, postgres-es, Argon2, JWT, Resend, and Cloudinary signing.

## Change rules

- Inspect the relevant aggregate, command/event types, application service, ports, adapter, router, DTO, and migration before changing a workflow.
- Preserve API compatibility unless the task explicitly approves a contract change.
- Database changes require ordered migrations and documented rollback/operational implications where feasible.
- Validate authentication and ownership at the server boundary; never trust client-supplied user or tenant ownership.
- Treat cookie attributes, refresh rotation, CORS, and token revocation as security-sensitive.
- Keep Nominatim integration separate from application PostGIS usage unless an approved task defines the relationship.
- Run cargo test from server/ for backend changes, or the narrowest relevant test during iteration followed by the complete suite before handoff when feasible.
- Report any known or newly observed failures separately from failures introduced by the change.
