# CQRS and Event Sourcing

## Current implementation

The backend depends on cqrs-es and postgres-es.

- `UserAccountAggregate` handles account registration and email verification. Its barber-capability event is legacy compatibility state; client capability is implicit for every account.
- `ClientProfileAggregate` handles client profile initialization, avatar changes, style-preference additions and barber follows.
- The actual client profile lifecycle is represented by `ClientProfileAggregate` and its `ClientProfileInitialized` event. There is no separate client signup-capability flag or account event.
- Both event streams are persisted in PostgreSQL.
- Both the account and client-profile projections use the same `UnifiedUserView` Rust type and physical `user_views` JSONB table.
- An email-verification recovery workflow initializes the client profile after email verification.
- Barber public profile data is also copied into `user_views` by a database trigger from the normalized `barber_profiles` table.

The current projection model has a key-boundary mismatch: account/client projections are keyed by `user_id`, while the SQL trigger inserts barber-profile data using `barber_id`. With distinct IDs, these do not represent one unified account row. Barber discovery and follow-target validation currently read the barber section through this mixed projection.

Shop and appointment source directories do not establish complete booking or shop features; inspect migrations, registered routes and connected use cases before treating a domain module as implemented.

## Recommended read-model boundary

A targeted refactor is recommended before extending the directory with barbershops and work arrangements:

1. Replace `user_views` with `account_views`, keyed by `user_id`, for identity and client-profile projections.
2. Keep `barber_profiles` as the canonical barber profile data source, keyed by `barber_id`. Use barber-scoped repository/query ports for profile reads, discovery and follow-target validation.
3. Repoint discovery and follow validation away from `user_views.barber_profile`, then stop the SQL trigger from writing barber rows into the account view.
4. Rename the Rust projection type to `AccountView` and use the physical table name `account_views`. The current development database can be recreated, so we do not need to preserve the flawed `user_views` table name.
5. Keep normalized shop, membership, branch and mobile-area data outside the account view. Add a separate shop read projection only if later query needs justify it.
6. Compute profile completion from canonical barber and arrangement data. A dedicated cached barber read model is optional only if measured query cost warrants it.

Do not rewrite the event store or put all domain entities in one JSONB document. Do not remove legacy event fields until persisted-event compatibility and API consumers have been reviewed.

See [read-model boundaries](read-models.md) for the verified schema/code findings, migration rename and phased compatibility plan.

## Rules for changes

1. Read aggregates and existing commands/events before changing behavior.
2. Keep domain invariants in the domain/application boundary; do not trust client-supplied owner IDs or roles.
3. Treat persisted event names and payloads as contracts; assess compatibility before changing them.
4. Do not mutate a read projection directly to implement a domain operation.
5. Make projections deterministic and safe to replay.
6. Test duplicate, ordering, replay and partial-failure cases where relevant.
7. Ensure saga/outbox failures are observable and have a deliberate retry/recovery strategy.
8. Verify read-model ownership and authorization at query boundaries.

## Projection consistency

Projection ownership must follow the identity of the thing being projected. An account view is keyed by account ID; a barber profile is keyed by barber ID; a shop is keyed by shop ID; and an appointment is keyed by appointment ID. Similar concepts do not make these identities interchangeable.

The profile-completion score is advisory and must not be used as an authorization or readiness gate. Publish, discoverability and future bookability are explicit domain states/conditions.
