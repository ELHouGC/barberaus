# Read-Model Boundaries and the User-View Refactor

**Status:** Proposed architecture for review; no code or schema change has been made.
**Applies to:** account/client profiles, barber profiles, barbershops, profile completion, and future appointments.

## 1. Current implementation (verified from source)

### Physical table

The current `user_views` migration defines one generic JSONB projection table:

- `view_id VARCHAR(255) PRIMARY KEY`
- `version BIGINT`
- `payload JSONB`
- `last_updated TIMESTAMPTZ`

### Rust projection shape

`UnifiedUserView` currently contains:

- `identity`
- `client_profile`
- `barber_profile`
- `user_id`
- `updated_at`

The same Rust view type/table is used by both `UserAccountAggregate` and `ClientProfileAggregate` projections through `create_cqrs_framework()`.

### The important identity mismatch

Account and client-profile aggregates use the account's `user_id` as their aggregate/view key.

The `barber_profiles` database trigger, however, inserts/updates `user_views` using `barber_id::text` as `view_id`. It writes `barber_profile` into that row and, when creating the row, sets the JSON `user_id` field to the barber ID.

For legacy provisioned rows where `barber_id = user_id`, this can look like one combined user view. For newly self-created profiles, the model intends `barber_id` to be distinct from `user_id`; therefore the account row and barber-profile row have different keys and are physically separate `user_views` rows. The public barber row is not actually unified with the owning account's identity/client row.

There are also current consumers coupled to this arrangement:
- Barber discovery reads public barber fields from `user_views.barber_profile`.
- Follow validation loads a barber ID through the same `UnifiedUserView` repository and checks its `barber_profile` section.
- The SQL trigger projects normalized `barber_profiles` columns into JSONB, separately from the account/client CQRS projection.

This is not a reason to rewrite the event store. It is a read-model ownership problem that should be corrected before adding more entity types.

## 2. Recommended target boundary

**Yes: perform a targeted read-model refactor. Do not turn `user_views` into a container for every business entity.**

Use a projection/read model per identity boundary:

### `user_views` — account-scoped view

Keep the existing table name initially, but define its semantic ownership as one row per authenticated account, keyed by `user_id`.

Its JSON payload should contain account/client information only:

- `identity`: identity and email-verification state.
- `client_profile`: client avatar, preferences, follows and client-specific preferences.
- optional account-level capability summary only when derived/maintained consistently from canonical ownership records.

It should not contain a copy of a separate barber's public profile, shop records, branch lists, service menus or appointments.

The Rust projection type should eventually be renamed from `UnifiedUserView` to an account-oriented name such as `AccountView` / `UserAccountView`. This is a code clarity refactor, not a requirement to rename the physical SQL table in the first migration.

### `barber_profiles` — canonical barber profile

Keep `barber_profiles` as the canonical normalized public barber profile source, keyed by `barber_id` and linked to its owner by nullable unique `user_id`.

For the first implementation, read barber details directly from this normalized table and join the relevant arrangement tables. Do not create a second copy in `user_views` merely to call it unified.

Discovery, follow-target validation, barber-profile read/update, and profile-completion calculation should use barber-scoped queries/repositories against the canonical source and its relational associations.

If a future workload demonstrates the need for a denormalized public directory projection, add a distinct `barber_directory_views` / `barber_profile_views` read model keyed by `barber_id`. It must be explicitly barber-scoped, rebuildable, and derived from canonical data. Do not add it pre-emptively.

### Barbershops and operational relationships

Keep these normalized relational records separate:

- `barbershops`
- `shop_memberships`
- `shop_branches`
- `barber_branch_assignments`
- `locations` (existing PostGIS source)
- `administrative_areas`
- `barber_mobile_service_areas`

Shop/branch search and management should query these relational records. Do not copy all memberships and branch details into the account's `user_views` JSONB payload.

A dedicated `shop_views` projection may be introduced only if a shop aggregate and its query needs justify it. The existing empty Rust `shop_view.rs` file is not evidence that a shop projection is implemented.

### Future services, schedule and appointments

Services, working hours, schedule exceptions and appointments will have their own normalized write models and purpose-built queries/read models. Appointment history should not be embedded in `user_views` or `barber_profiles`.

## 3. Profile completion and readiness

Do not store a manually maintained `completion_percentage` in `user_views` or `barber_profiles`.

A server-side completion calculator should evaluate canonical data and return:

- completion percentage
- scoring/checklist version
- completed sections
- pending sections
- separate readiness flags

The initial implementation can calculate this on demand with SQL/application queries. If measurement later shows it is too expensive, cache it in a dedicated barber-profile read model and invalidate/rebuild it when source data changes.

The percentage is advisory. It does not authorize publication, local discovery, shop membership or booking.

Readiness remains independent:
- **Profile created:** minimum public identity and specialty data are valid and the account owns the profile.
- **Published:** the barber explicitly submitted the minimal profile; publication is not verification.
- **Discoverable:** published profile plus at least one valid active shop-branch assignment or mobile service area, with a matching discovery query path.
- **Bookable (future):** at least one active bookable service and valid availability, with an eligible delivery arrangement.

## 4. Capability and ownership

The canonical answer to “does this account own a barber profile?” is:

`EXISTS (SELECT 1 FROM barber_profiles WHERE user_id = authenticated_user_id)`

Do not rely on the public barber view key to infer the owner.

The existing `identity.has_barber_profile` JSON field and `UserAccountAggregate.BarberProfileEnabled` event are legacy capability representations. During migration:
- do not use the JSON boolean as the authorization authority;
- derive capability from the ownership association at the API/application boundary;
- preserve compatibility fields temporarily if existing client payloads require them;
- only retire the old projection/event path after consumers and persisted-event compatibility have been reviewed.

The active JWT/session workspace (`CLIENT` or `BARBER`) remains separate from capability. A barber profile can exist while login defaults to the client workspace.

## 5. Refactor and migration sequence

Do this incrementally; do not rewrite applied migrations or the event store.

1. **Map consumers and invariants.** Inventory every read of `UnifiedUserView.barber_profile`, every query of `user_views`, and all view-repository callers. Add tests that cover account IDs distinct from barber IDs.
2. **Introduce barber-scoped read/query ports.** Provide queries for owned barber profile, public barber profile, discovery, and follow-target validation using `barber_profiles` and normalized relations.
3. **Move consumers.** Repoint discovery and follow validation away from `user_views.barber_profile`. Verify existing follows and public profile behavior.
4. **Stop new mixed projection writes.** Add a new migration to remove/replace the `barber_profiles` trigger that writes into `user_views`. Do not drop existing JSONB data until all readers have moved and rollback requirements are understood.
5. **Narrow the account view type.** Remove `barber_profile` from the account/client view contract, rename the Rust type where practical, and keep the physical table name `user_views` initially.
6. **Add shop and mobile tables.** Create new ordered migrations for barbershops, memberships, branches, barber-branch assignments and administrative-area coverage, with foreign keys and authorization constraints.
7. **Compute completion from canonical data.** Add the completion calculator and readiness query. Cache only if measured need justifies it.
8. **Retire compatibility artifacts.** Remove deprecated boolean/trigger logic only after API consumers, old rows and event replay compatibility are covered by tests.

Each phase must be tested from a clean database and from the currently supported prior migration state. Keep rollback/data-preservation notes with the migration.

## 6. What we are not doing

- No full CQRS/event-store rewrite.
- No universal JSONB document containing accounts, shops, branches, services and appointments.
- No duplicate copy of barber profile data in the account view.
- No new barber-profile view table until a real query/performance need is established.
- No percentage-based gate for publication or discovery.
- No physical table rename just for naming aesthetics during the first migration.

## 7. Acceptance criteria

- Account/client view rows are keyed by authenticated `user_id` and no longer require a barber profile to share that key.
- A barber profile with a distinct `barber_id` resolves its owner through `barber_profiles.user_id`.
- Discovery and follow validation work without reading `user_views.barber_profile`.
- Account/client projection replay does not overwrite or depend on barber-profile data.
- Shop/branch/mobile data remains normalized and queryable without being copied into the account JSONB payload.
- Profile completion and readiness are derived from canonical source data and tested independently.
- Existing account/client profile and follow behavior remains intact during migration.
