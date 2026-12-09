---
name: rust-axum-backend
description: Use for Rust server work in Barberaus, including Axum routes, handlers, application services, domain logic, SQLx persistence, authentication, integrations, and backend tests.
---

# Rust / Axum Backend Workflow

## Inspect first

Inspect the relevant route, handler, DTO, application service, port, aggregate, repository/adapter, migration, and tests. Read server/AGENTS.md and the relevant backend architecture documentation.

## Preserve boundaries

- Transport owns HTTP extraction, status codes, DTO conversion, and response mapping.
- Application services orchestrate use cases.
- Domain aggregates own invariants and emit domain events.
- Ports define required capabilities; infrastructure adapters implement them.
- Use authenticated context for ownership.
- Do not add direct projection writes as a shortcut around domain behavior.

## Persistence and events

- Inspect the current event stream and projection before changing persisted event behavior.
- Treat event names and payload shapes as compatibility-sensitive.
- Make projections deterministic and replay-safe.
- Add migrations rather than silently rewriting applied schema history.
- Document transaction boundaries and failure/retry behavior.

## Security

Review authentication, ownership, cookie/CORS behavior, input validation, logging, and secret handling for affected endpoints. Do not expose secrets or private profile fields.

## Verification

Run focused tests and then cargo test from server/ when feasible. Record any pre-existing failure separately from newly introduced failures.
