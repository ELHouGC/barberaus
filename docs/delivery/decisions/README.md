# Architecture Decision Records

Use this directory for material architecture decisions that affect boundaries, data ownership, persistence, security, deployment, or compatibility.

## Rules

- Record a decision when it is made or explicitly approved, not by guessing historical intent.
- An implementation observation is not proof of why the original decision was made.
- Keep each ADR focused and immutable after acceptance; supersede it with a new ADR when needed.
- Link related specifications, PRs, and code locations.
- Use statuses: Proposed, Accepted, Rejected, Deprecated, Superseded.

## Current decisions

- [ADR-0001 — MapLibre GL JS and credit-aware vector tiles](ADR-0001-maplibre-and-credit-aware-vector-tiles.md) — accepted renderer/provider direction and Stadia caching/usage constraints.
- [ADR-0002 — Shop lifecycle aggregate and normalized spatial projections](ADR-0002-shop-aggregate-and-postgis-projections.md) — proposed B2 persistence and projection baseline; retry-on-access recovery is verified, while durable retry processing remains an operational consideration.
- [ADR-0003 — Shop membership, manager authority and ownership transfer](ADR-0003-shop-membership-and-ownership-lifecycle.md) — retained membership history, separate manager grants, two-party ownership transfer and server-side resource authorization.
- [ADR-0007 — Barber mobile service areas](ADR-0007-barber-mobile-service-areas.md) — locality-based mobile/home-visit coverage; owner-scoped area API and unified shop/mobile discovery are implemented and locally verified.
- [ADR-0008 — Shop tenant context and multi-shop switching](ADR-0008-shop-tenant-context-and-switching.md) — proposed selected-shop context within the Barber workspace; backend authorization finalization is a B2 acceptance prerequisite and picker/switching UX precedes B3.
- [ADR-0009 — Durable notifications and real-time delivery](ADR-0009-notification-delivery-and-realtime.md) — accepted PostgreSQL inbox/outbox, Redis Pub/Sub fan-out, authenticated Axum SSE and separate FCM/APNs background delivery; native Android/iOS transport proofs remain implementation gates.
- [ADR-0010 — Account deletion and retained history](ADR-0010-account-deletion-and-retained-history.md) — proposed non-owner deletion saga, shop-relationship transitions, pseudonymization and external avatar cleanup; implementation is on PR #25 and requires local verification/product review.

## Template

    # ADR-NNNN — Decision title
    - Status: Proposed
    - Date: YYYY-MM-DD
    - Decision owners: Product owner / engineering

    ## Context
    What problem or constraint requires a decision?

    ## Decision
    What was chosen?

    ## Alternatives considered
    What credible alternatives were considered?

    ## Consequences
    Benefits, trade-offs, risks, and follow-up work.

    ## Evidence and references

No historical ADRs are pre-populated by the documentation foundation because the original rationale for existing patterns has not been established. Existing implementation patterns are described in the architecture documents instead.
