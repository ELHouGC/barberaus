# Barberaus Documentation

This directory is the maintained project knowledge base. It supplements, rather than replaces, the root, client, and server setup and implementation guides.

## Start here

| Need | Canonical document |
|---|---|
| Understand current progress | [Project status](delivery/project-status.md) |
| Continue development | [Next task](delivery/next-task.md) |
| Understand the release sequence | [Roadmap](delivery/roadmap.md) |
| Check V1 completion conditions | [V1 release checklist](delivery/release-v1-checklist.md) |
| Review the server-to-client implementation and persistence gaps | [Implementation audit](audits/server-client-implementation-audit-2026-12-09.md) |
| Understand product intent | [Product vision](product/vision.md) |
| Know what is in/out of V1 | [Product scope](product/scope.md) |
| Understand system boundaries | [System overview](architecture/system-overview.md) |
| Work on backend or frontend | [Backend](architecture/backend.md) / [Frontend](architecture/frontend.md) |
| Work on data, projections or events | [Database](architecture/database.md) / [Read models](architecture/read-models.md) / [CQRS and event sourcing](architecture/cqrs-event-sourcing.md) |
| Follow setup and verification | [Development setup](engineering/development-setup.md) / [Testing](engineering/testing.md) |
| Resume after handoff | [Handoff conventions](handoffs/README.md) |

## Product

- [Product decision records](product/decisions/README.md)
- [Vision](product/vision.md)
- [Scope and release boundaries](product/scope.md)
- [Primary user journeys](product/user-journeys.md)
- Specifications:
  - [V1 client onboarding](product/specs/v1-client-onboarding.md)
  - [Authentication](product/specs/authentication.md)
  - [Client profile](product/specs/client-profile.md)
  - [Haircut preferences](product/specs/haircut-preferences.md)
  - [Future features](product/specs/future-features.md)
  - [Become a Barber](product/specs/barber-onboarding.md) — ownership, immediate publication, specialties, branches, and implementation sequence.
  - [Reservations and Appointments](product/specs/reservations-and-booking.md) — priority product direction for services, work arrangements, availability, reservation lifecycle, and conflict prevention.
  - [Community and Sharing](product/specs/community-sharing.md) — deferred product direction for barber portfolios, client sharing, feeds, privacy, and moderation.

## Architecture

- [System overview](architecture/system-overview.md)
- [Backend architecture](architecture/backend.md)
- [Frontend architecture](architecture/frontend.md)
- [Database design and migrations](architecture/database.md)
- [Authentication and sessions](architecture/authentication-and-sessions.md)
- [CQRS and event sourcing](architecture/cqrs-event-sourcing.md)
- [Read-model boundaries](architecture/read-models.md) — account/client view, barber profile queries, shop projections and the targeted refactor plan.
- [External integrations and native capabilities](architecture/external-integrations.md)
- [Architecture decision records](delivery/decisions/README.md) — includes [ADR-0001: MapLibre and credit-aware vector tiles](delivery/decisions/ADR-0001-maplibre-and-credit-aware-vector-tiles.md).

## Audit

- [Server-to-client implementation audit (2026-12-09)](audits/server-client-implementation-audit-2026-12-09.md) — current implementation, API integration, mocked screens, persistence, verification gaps, and ordered closure plan.

## Delivery and handoffs

- [Project status](delivery/project-status.md) — current, evidence-based snapshot.
- [Next task](delivery/next-task.md) — exactly one actionable task.
- [Roadmap](delivery/roadmap.md) — planned milestones and scope.
- [Arabic localization and RTL branch roadmap](delivery/arabic-rtl-localization-roadmap.md) — scoped plan, six-hour target, acceptance criteria, and portfolio evidence for `feat/arabic-rtl-localization`.
- [V1 release checklist](delivery/release-v1-checklist.md).
- [Handoff conventions](handoffs/README.md).

## Engineering

- [Development setup](engineering/development-setup.md)
- [Testing strategy](engineering/testing.md)
- [Database migrations](engineering/database-migrations.md)
- [Security notes](engineering/security.md)
- [Deployment readiness](engineering/deployment.md)

## Codex / agent workflow

- Root operating rules: [AGENTS.md](../AGENTS.md)
- Client-specific rules: [client/AGENTS.md](../client/AGENTS.md)
- Server-specific rules: [server/AGENTS.md](../server/AGENTS.md)
- Repository-local skills: [.agents/skills/](../.agents/skills/)

Skills provide reusable procedures. Product requirements and architecture decisions remain in docs; do not duplicate the full documentation inside skills.

## Document status conventions

Use these labels consistently:

- **Confirmed** — explicitly decided by the product owner.
- **Proposed** — a recommendation awaiting approval.
- **Pending** — not yet decided or verified.
- **Implemented** — present in the repository.
- **Verified** — checked by an actual test, build, device run, or other named evidence.
- **Deprecated** — superseded; retain only when useful for historical traceability.

A source-code observation is not automatically a product requirement. A planned feature is not implemented merely because it appears on the roadmap.
