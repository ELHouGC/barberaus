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
4. 20260925213950_account_views.sql
5. 20261009184848_index_for_user_gender.sql
6. 20261107194740_barber_location.sql

Inspect the actual SQL before relying on table/column details. The migration filenames alone are not a complete schema specification.

## Current event and projection data

The current implementation uses `user_views`, a generic JSONB table, and a Rust `UnifiedUserView` containing identity, client and barber sections. Both account and client-profile CQRS projections use that type/table.

The barber-profile SQL trigger writes into the same table using `barber_id`, while account/client projections use `user_id`. With different identifiers this creates two rows for one real person, so the current model is not reliably unified.

## Confirmed target read model

The target table and projection are:

- Physical table: `account_views`.
- Primary key: `user_id UUID REFERENCES user_credentials(user_id)`.
- Rust projection type: `AccountView`.
- Payload sections: account identity and client profile only.
- The same `account_views` row is projected by both `UserAccountAggregate` and `ClientProfileAggregate`, because both aggregate streams are keyed by the same authenticated `user_id`.

Barber data remains canonical in `barber_profiles`, keyed by `barber_id`, and linked to the account via nullable unique `user_id`. The barber projection trigger into the account view is removed. Discovery and follow-target validation use barber-scoped repository queries instead.

Do not add shop, branch, mobile-area, service, schedule or appointment details to the account JSONB payload. Profile completion is calculated from normalized source data.

See [read-model boundaries](read-models.md) for the target schema, compatibility plan and phased implementation.

## PostGIS and Nominatim

The Compose environment includes an application PostGIS database and a separate self-hosted Nominatim database/service configured to import an Algeria OpenStreetMap dataset. The Barberaus API uses the configured Nominatim instance for authenticated reverse lookup and text place search. A client-confirmed search point is transient: it is submitted for PostGIS discovery queries but is not persisted in the client profile, CQRS events, or account read model. B2 intends to reuse this same Nominatim/OSM source for town/commune selection; verify the availability of suitable OSM object references and polygon geometry before finalizing the mobile-coverage schema. Any persisted coverage geometry belongs in the application PostGIS database, not in the client's transient location state.

The product direction is not defined as Algeria-only by this infrastructure choice.

## Migration operation

Migrations are currently applied manually in filename order. There is no migration command in the server Cargo manifest and the server does not apply migrations at startup. See [database migrations](../engineering/database-migrations.md).

For the account-view refactor, the product owner has explicitly confirmed that the current development database contains no important data to preserve. The implementation target is to rename the original migration file to `20260925213950_account_views.sql` and rewrite its SQL to create `account_views`. The pinned `postgres-es 0.5.0` view adapter requires a `view_id` column, so this column stores `user_id` as UUID text. The current development database will be recreated and migrations reapplied from empty. This allowance applies only to the local development database; valuable shared/production data requires a separate forward migration.

## Schema documentation rule

When changing schema:
- Use the agreed migration filename and table names consistently in source, setup docs and tests.
- Record whether the migration is a clean-reset development migration or a data-preserving forward migration.
- Document new tables, indexes, constraints, data ownership, and rollback considerations.
- Update this document if the logical data model materially changes.
- Test the complete migration sequence from an empty database.
