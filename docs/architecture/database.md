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
7. 20261218190000_b2_shop_foundation.sql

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

## B2 shop foundation

The B2 foundation migration `20261218190000_b2_shop_foundation.sql` creates:

- `shops` — shared shop identity, owner account, and a reference to the owner's active membership.
- `shop_memberships` — one row per membership lifecycle. Active and pending states require a user reference; terminated/rejected/withdrawn rows are retained. Rejoining is a new membership row.
- `shop_branches` — shop-owned branches with one unique canonical `locations.location_id`, required per-shop unique display name, and reversible active/deactivated state.
- `shop_audit_events` — ordered relational audit projection for each shop aggregate stream. Actor references can become null after account deletion; retained history is displayed as “Deleted account”.

Shop and branch lifecycle commands are represented by a `ShopAggregate` event stream. Relational rows are projections for operational reads and later PostGIS discovery. They do not belong in `account_views`. See [ADR-0002](../delivery/decisions/ADR-0002-shop-aggregate-and-postgis-projections.md).

The current development database is disposable, so this B2 migration is designed for validation from a clean empty database without backfilling development rows. This is not a data-reset strategy for shared or production databases.

The first implementation slice only supports private draft creation, an initial explicitly confirmed branch, owner-only branch addition/deactivation/reactivation, and listing active memberships. Membership requests/invitations, manager permissions, ownership transfer, barber-to-branch assignments, publication eligibility and mobile coverage are not yet implemented.

## PostGIS and Nominatim

The Compose environment includes an application PostGIS database and a separate self-hosted Nominatim database/service. The committed development configuration imports an Algeria OpenStreetMap extract because of local storage/compute capacity; this is not a product, schema, or country-availability restriction, and the development database can be re-imported with a larger or different extract when needed. Barberaus is designed for worldwide availability. The API uses the configured Nominatim instance for authenticated reverse lookup and text place search. A client-confirmed search point is transient: it is submitted for PostGIS discovery queries but is not persisted in the client profile, CQRS events, or account read model. B2 reuses the same Nominatim/OSM source for towns/communes or their local equivalents worldwide. Keep the coverage model country-neutral and capable of representing differing administrative hierarchies; verify suitable OSM object references and polygon geometry using the current extract or a re-import before finalizing the mobile-coverage schema. Any persisted coverage geometry belongs in the application PostGIS database, not in the client's transient location state.

The product is intended for worldwide availability. Local development imports may be regional subsets selected to fit available resources; production data coverage and Nominatim capacity must match the intended service footprint.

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
