---
name: cqrs-event-sourcing
description: Use when changing Barberaus aggregates, commands, events, event stores, sagas, JSONB projections, read models, or persistence consistency.
---

# CQRS and Event Sourcing Workflow

## Before changing behavior

- Read docs/architecture/cqrs-event-sourcing.md and the relevant aggregate, command/event types, saga, projection, repository, migrations, and tests.
- Identify the authoritative write model and the read model affected.
- Confirm current event history and compatibility constraints.

## Rules

- Keep invariants in aggregate/domain behavior.
- Treat persisted event names and payload shapes as durable contracts.
- Avoid direct mutation of derived projections for domain operations.
- Make projection logic deterministic and safe to replay.
- Consider duplicate delivery, event ordering, replay, and partial failure.
- Make saga failure visibility and recovery behavior explicit.
- Derive user ownership from authenticated server context.

## Tests

Cover aggregate invariants, command outcomes, projection behavior, and replay/duplicate cases where relevant. Reproduce known projection failures before changing them. Do not silently alter replace/append semantics for preferences; obtain product approval where behavior is unspecified.
