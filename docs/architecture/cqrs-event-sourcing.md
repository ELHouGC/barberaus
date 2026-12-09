# CQRS and Event Sourcing

## Current implementation

The backend depends on cqrs-es and postgres-es. The server README describes:
- A user-account aggregate for registration, email verification, and client/barber profile activation.
- A client-profile aggregate for initialization, avatar updates, style-preference additions, and follow behavior.
- Event streams persisted in PostgreSQL.
- A unified user view projected into a JSONB table.
- An email-verification saga that listens for EmailVerified and initializes the client profile.

The current implementation contains more domain concepts than the connected API workflows. Follow behavior is not exposed as a registered route, and shop/appointment directories do not establish complete features.

## Rules for changes

1. Read the aggregate and existing commands/events before changing behavior.
2. Keep invariants in aggregate/domain behavior.
3. Treat event names and payloads as persisted contracts; assess compatibility before changing them.
4. Do not mutate a read projection directly to implement a domain operation.
5. Make projections deterministic and safe to replay.
6. Test duplicate, ordering, and replay cases where relevant.
7. Ensure saga failures are observable and have a deliberate retry/recovery strategy.
8. Verify read-model ownership and authorization at query boundaries.

## Projection consistency

The root README records a failing style-preference projection test caused by duplicate style values in the projected view. Reproduce the failure against the current code before fixing it. Do not assume that appending selections and replacing selections are equivalent product semantics.

## Further documentation needed

As implementation evolves, add diagrams or event catalogs for individual aggregates. Only document event behavior verified from source and tests.
