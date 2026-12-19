# CQRS and Event Sourcing

## Current implementation

The backend uses `cqrs-es 0.5` and `postgres-es 0.5`.

- `UserAccountAggregate` handles account registration and email verification only.
- Barber capability is derived from the canonical nullable-unique ownership relation `barber_profiles.user_id`; there is no account-level barber boolean, command, or event.
- `ClientProfileAggregate` handles client-profile initialization, avatar changes, style-preference additions and barber follows.
- Client-profile initialization after email verification is driven by the durable verification-recovery workflow.
- Both account and client-profile events are persisted in PostgreSQL. Their JSONB read projections use `AccountView` and the shared `account_views` table, keyed by the account ID.
- `barber_profiles` remains the canonical public barber profile, keyed by `barber_id`; repository queries use `user_id` only to resolve account ownership.
- `ShopAggregate` stores one event stream per `shop_id`. A custom `Query<ShopAggregate>` projects committed events atomically into the normalized shop, membership, branch and audit tables, and the existing PostGIS `locations` table.

## GenericQuery versus custom Query

Use `GenericQuery` with `PostgresViewRepository` for serialized materialized views such as `AccountView`. This is the standard adapter for a `ViewRepository` and one view record.

The shop projection has different requirements: one shop event must update multiple normalized relational tables and may insert/update PostGIS data in the same transaction. A custom implementation of the `cqrs_es::Query<ShopAggregate>` trait is appropriate here. Replacing it with `GenericQuery` would not automatically improve performance; it would move the data toward a serialized view and make relational constraints/spatial querying less direct. Keep the relational projection unless measured workload later justifies an additional purpose-built read model.

The custom query dispatch contract returns `()`, so projection failures cannot be returned directly through aggregate command execution. The current shop projection logs failures, uses a per-shop advisory transaction lock and bounded sequence-gap retries. This is not durable recovery. Add failure tracking/replay or another explicit repair mechanism, and verify mutation-response consistency, before production acceptance.

## Event compatibility

The current development database is disposable and can be recreated from empty migrations. On that basis, the unused legacy `BarberProfileEnabled` account event, its command and aggregate boolean have been removed; barber ownership is resolved only from `barber_profiles.user_id`.

Do not apply this cleanup to a shared or production event store without an explicit event migration/upcasting strategy. Persisted event names and payloads are contracts whenever existing event data must remain readable.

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
