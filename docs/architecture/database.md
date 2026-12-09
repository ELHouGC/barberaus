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

## Event and projection data

The server README describes event stores for user/account and client-profile behavior and a unified user-view projection stored as JSONB. The email-verification saga listens for EmailVerified and initializes the client profile.

Do not treat projection rows as independent write models. Follow the aggregate/event path for domain changes and verify projection consistency.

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
