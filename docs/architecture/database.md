# Database and Persistence Architecture

## Current persistence technologies

- PostgreSQL, with PostGIS enabled in the Compose configuration.
- SQLx for relational access.
- cqrs-es / postgres-es for event-sourced aggregates.
- JSONB user-view projection.
- Redis for refresh-session and token-revocation state.

## Current migration inventory

The inspected repository contains these migrations, in filename order:

1. 20260920131134_init_auth_schema.sql
2. 20260920141732_init_cqrs_events.sql
3. 20260920175008_email_verification.sql
4. 20260925213950_user_view.sql
5. 20261009184848_index_for_user_gender.sql
6. 20261107194740_barber_location.sql

Inspect the actual SQL before relying on table/column details. The migration filenames alone are not a complete schema specification.

## Current event and projection data

The physical `user_views` table is a generic JSONB projection keyed by `view_id`. The Rust `UnifiedUserView` contains `identity`, `client_profile` and `barber_profile` sections. Both the user-account and client-profile CQRS projections use this table and view type.

The current barber-profile SQL trigger also writes `barber_profile` into `user_views`, but keys that row by `barber_id`. Account/client projections are keyed by `user_id`. This only appears unified for legacy records where both IDs happen to match; self-created barber profiles are designed to have a distinct `barber_id`, so the owner account and public barber profile occupy different rows.

Discovery and follow-target validation currently depend on that mixed projection. Treat this as a read-model boundary to correct, not as a reason to rewrite the event store.

## Recommended read-model boundary (proposed)

- Keep the existing physical `user_views` table initially, but make it account-scoped: one row keyed by authenticated `user_id`, containing identity and client-profile data only.
- Keep `barber_profiles` as the canonical barber-profile source, keyed by `barber_id` and linked to its owner through nullable unique `user_id`. Read barber data and its shop/branch/mobile relationships through barber-scoped queries.
- Do not create a barber-profile projection table until a demonstrated query or performance need justifies one.
- Keep barbershops, memberships, branches, mobile service areas, services, schedules and appointments in their own normalized relational models and purpose-built read queries. Do not embed them in the account JSONB payload.
- Calculate profile-completion percentage from canonical data. Do not store it as a mutable source-of-truth field in `user_views` or `barber_profiles`.

See [read-model boundaries](read-models.md) for the verified current behavior, target shape, consumer migration and acceptance criteria.

## PostGIS and Nominatim

The Compose environment includes an application PostGIS database and a separate Nominatim database/service configured to import an Algeria OpenStreetMap dataset. The current application API does not call Nominatim, and current location input is not persisted or used for server discovery.

The product direction is not defined as Algeria-only by this infrastructure choice.

## Migration operation

Migrations are currently applied manually in filename order. There is no migration command in the server Cargo manifest and the server does not apply migrations at startup. See [database migrations](../engineering/database-migrations.md).

## Schema documentation rule

When changing schema:
- Add a new ordered migration; do not rewrite an applied migration without an explicit data migration plan.
- Document new tables, indexes, constraints, data ownership, and rollback considerations.
- Update this document if the logical data model materially changes.
- Test from a clean database and, where relevant, from the previous supported schema.
