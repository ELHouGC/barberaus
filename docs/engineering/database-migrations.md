# Database Migration Workflow

## Current behavior

- Migrations live in server/migrations/.
- They are ordered by timestamp in their filenames.
- The current setup guide instructs developers to apply them manually in filename order.
- The server does not run migrations at startup.
- The current Cargo manifest does not define a migration-runner command.

## Change requirements

- Add new migrations for schema changes.
- Do not silently edit an already-applied migration.
- Keep migrations deterministic and safe for the supported upgrade path.
- Document any data backfill, locking, downtime, or destructive operation.
- Verify the migration on a clean database.
- Verify upgrade from the prior supported schema where feasible.
- Document recovery/rollback limitations; not every data migration can be safely reversed.

## Future improvement

A migration runner and CI validation are roadmap items, not current capabilities. Choose a migration tool only after assessing SQLx migration support, current deployment operations, and compatibility with the existing schema history.
