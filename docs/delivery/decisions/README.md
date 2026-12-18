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
- [ADR-0002 — Shop lifecycle aggregate and normalized spatial projections](ADR-0002-shop-aggregate-and-postgis-projections.md) — proposed B2 persistence and projection baseline; projection recovery remains an open production requirement.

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
    Relevant specs, source paths, tests, PRs, or external documentation.

No historical ADRs are pre-populated by the documentation foundation because the original rationale for existing patterns has not been established. Existing implementation patterns are described in the architecture documents instead.
