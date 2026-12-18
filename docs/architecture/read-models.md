# Account Views and Domain Read Models

**Status:** The account/client read-model refactor is implemented in PR #21. The client-capability cleanup is included in that implementation. The reset instructions apply only to the disposable local development database.

## 1. Decision

Refactor the current `UnifiedUserView` into an account-scoped projection named **`AccountView`**.

Rename the physical JSONB table from `user_views` to **`account_views`** and rename the migration file from:

- Current: `20260925213950_user_view.sql`
- Target: `20260925213950_account_views.sql`

The account-view table will represent one authenticated account, keyed by `user_id`. It will contain identity/account data and the client-profile section. It will not contain a barber profile, shop, branch, service, schedule or appointment.

The schema/migration may be rewritten for the current development database because the product owner has confirmed that no important database data needs to be preserved. The implementation must still preserve the behavior and API contracts of existing working functionality. This is permission to reset/recreate the current development schema, not permission to discard production or customer data in any future environment.

## 2. Current implementation (verified from source)

### Physical table

The current `20260925213950_user_view.sql` creates:

- `user_views.view_id VARCHAR(255) PRIMARY KEY`
- `version BIGINT`
- `payload JSONB`
- `last_updated TIMESTAMPTZ`

The Rust `UnifiedUserView` currently contains:

- `user_id`
- `identity`
- `client_profile`
- `barber_profile`
- `updated_at`

Both `UserAccountAggregate` and `ClientProfileAggregate` project the same Rust view type into the same physical table.

### Current key mismatch

Account and client projections use the authenticated `user_id` as their aggregate/view key.

The barber-profile database trigger in `20261213000001_barber_discovery_profiles.sql` writes to `user_views` using `barber_id::text` as `view_id`.

For legacy provisioned profiles where `barber_id = user_id`, the records can appear unified. For self-created profiles, `barber_id` is deliberately a separate identifier, so the account projection and barber-profile projection become separate physical rows. The current table therefore does not reliably represent one account.

### Consumers that must be refactored

The following existing implementation depends on the mixed projection:

- `create_cqrs_framework()` creates account/client view repositories against `user_views`.
- `UnifiedUserView` has a barber section.
- `PgBarberDiscoveryRepository` reads barber public fields from `user_views.barber_profile`.
- `ClientProfileApp::follow_barber()` loads a barber ID through the account/client view repository and validates its barber section.
- The SQL trigger copies `barber_profiles` into the JSONB table.

All these paths must be updated together. Renaming only the SQL table would break existing code.

## 3. Target account-view schema

The target physical table is:

~~~sql
CREATE TABLE account_views (
    view_id VARCHAR(255) PRIMARY KEY,
    version BIGINT NOT NULL DEFAULT 0,
    payload JSONB NOT NULL,
    last_updated TIMESTAMPTZ NOT NULL DEFAULT CURRENT_TIMESTAMP
);
~~~

**Important adapter constraint:** the pinned `postgres-es 0.5.0` `PostgresViewRepository` implementation hardcodes the `view_id` column in its INSERT, UPDATE and SELECT statements. We therefore keep the standard `view_id` column and store the authenticated `user_id` as UUID text in it. The logical identity of an account view is the account's `user_id`; the physical column remains `view_id` to stay compatible with the existing CQRS adapter. Changing the column to a UUID `user_id` primary key would require replacing/customizing that adapter, which adds no value for this refactor.

The migration should document this convention. It must not add barber IDs as separate view IDs.

Keep the useful JSONB indexes, renamed consistently (for example, `idx_account_views_identity_email`, `idx_account_views_identity_verified`, `idx_account_views_client_city`, `idx_account_views_client_styles`, and `idx_account_views_client_followed_barbers`). Remove the old barber-section indexes because barber data no longer lives here.

The `payload` should conceptually contain:

~~~json
{
  "user_id": "authenticated account UUID",
  "identity": {
    "email": "...",
    "full_name": "...",
    "date_of_birth": null,
    "gender": null,
    "is_email_verified": true
  },
  "client_profile": {
    "is_initialized": true,
    "avatar": null,
    "onboarding_completed": true,
    "city": null,
    "search_radius_km": 10,
    "selected_styles": [],
    "followed_barber_ids": []
  },
  "updated_at": "..."
}
~~~

The `has_barber_profile` field is retained temporarily as a legacy projection/API compatibility summary. It is not an authorization source of truth; ownership is checked against `barber_profiles.user_id`. Remove the field from the account projection after all current consumers are migrated. Exact API response DTOs can retain a computed field during that transition.

### Rust type and repository names

- Rename `UnifiedUserView` to `AccountView`.
- Remove `BarberProfileViewSection` from this projection type.
- Keep `IdentityViewSection` and `ClientProfileViewSection`. Retain the legacy `has_barber_profile` event-derived summary only during the compatibility transition; do not trust it for authorization.
- Keep the standard `view_id` property/column because of the pinned adapter contract. Its value is always `user_id.to_string()`.
- Name the two typed repository aliases by their aggregate responsibility (for example, `ClientProfileViewRepository` and `UserAccountViewRepository`) while both point to the same `account_views` table.
- Both `UserAccountAggregate` and `ClientProfileAggregate` may continue projecting to this same account view because both aggregate IDs are the same authenticated `user_id`.
- Configure both repositories against `account_views`.

The table is not a generic bucket for different aggregate identities. It is specifically the account read model.

## 4. Barber profile read model

Keep `barber_profiles` as the canonical normalized public barber-profile source, keyed by `barber_id`, with nullable unique `user_id` as its optional owner relationship.

For the planned self-onboarding:
- the account ID comes from `AuthContext`;
- the server generates a separate `barber_id`;
- `barber_profiles.user_id` associates the account with its barber profile;
- authorization checks ownership through this relationship.

Do not write barber-profile fields into `account_views`. Remove the SQL triggers/functions that project `barber_profiles` into the account view.

Do not add a second barber JSONB view pre-emptively. Start with barber-scoped SQL query/repository ports over the canonical normalized data. If query measurements later justify a denormalized projection, add a separate `barber_profile_views` (or equivalent) keyed by `barber_id`, with an explicit rebuild strategy.

### Discovery query

Refactor `PgBarberDiscoveryRepository` to read:

- public barber identity, listing state, image, specialties, rating and availability from `barber_profiles`;
- the nearest matching location from existing PostGIS `locations` joined through the current `barber_location_assignments` until that relationship is migrated to shop branches;
- follower count from account-scoped rows in `account_views`, by inspecting `client_profile.followed_barber_ids`.

The client search point remains transient. Keep the existing radius, distance, nearest-location, one-result-per-barber and result-limit behavior.

### Follow/unfollow compatibility

Keep `BarberFollowed` and `BarberUnfollowed` on the existing client-profile aggregate. The followed IDs remain in `account_views.payload.client_profile.followed_barber_ids`.

Replace the current target-validation step in `ClientProfileApp::follow_barber()` with a dedicated barber-profile repository query by `barber_id`. Preserve the currently intended validation semantics (profile exists/initialized, self-follow rejection, duplicate-follow rejection) and error mapping. Do not load a barber ID as if it were an account-view key.

## 5. Capability and active workspace

A barber profile is owned when:

~~~sql
EXISTS (
    SELECT 1
    FROM barber_profiles
    WHERE user_id = $authenticated_user_id
)
~~~

This normalized ownership association is the source of truth. The account JSONB view and the legacy account-aggregate capability flag are not authorization sources.

- IdentityViewSection.has_barber_profile has been removed from AccountView.
- The legacy BarberProfileEnabled event remains deserializable and replayable, but the account projection intentionally ignores it. It does not prove current ownership.
- The auth response includes user.has_barber_profile, computed from barber_profiles.user_id at the application/auth boundary.
- The legacy user_credentials.is_barber_profile_active column is dropped after the discovery migration's one-time backfill. Runtime authentication no longer reads or writes it.
- The JWT and Redis refresh metadata use active_workspace (CLIENT or BARBER) to represent the selected session workspace. Old active_profile keys are accepted as aliases while decoding existing tokens/refresh records.
- Signup verification and login always begin in the CLIENT workspace, even when the account already owns a barber profile.
- Refresh rotation preserves the selected workspace and re-resolves capability from the canonical ownership query for the response.
- Explicit workspace switching is the next B1 slice: the server must verify ownership before creating a BARBER workspace session. Switching to CLIENT must remain available.

This keeps capability and session context independent without adding a second ownership record.

### Client capability is implicit

Every registered account starts with the client experience. There is no separate client signup-capability state.

- `ClientProfileAggregate` and `ClientProfileInitialized` represent whether the actual client profile has been initialized.
- The unused `has_client_profile` identity flag, `EnableClientProfile` command and `ClientProfileEnabled` account event are removed. A source-use check found no application/API caller for that command; its only behavior was to set the redundant flag.
- The current development database and event store are disposable. Reset them after this change; old event rows containing `ClientProfileEnabled` are intentionally not supported by the cleaned event enum.
- This is not a production data-migration strategy. Any future environment with valuable historical events must retain an event upcaster/compatibility path rather than applying this cleanup directly.

## 6. Other domain data stays separate

Do not add these to `account_views`:

- `barbershops`
- `shop_memberships`
- `shop_branches`
- `barber_branch_assignments`
- `administrative_areas`
- `barber_mobile_service_areas`
- future barber services, schedules or appointments.

These remain normalized domain records with dedicated query paths. A shop-specific read model should only be introduced if a shop aggregate and its query needs justify one.

## 7. Migration and reset strategy

The product owner has confirmed there is no important development data to preserve. For the current development database, prefer a clean, deterministic schema rather than maintaining compatibility with the flawed `user_views` layout.

1. Rename the migration file to `20260925213950_account_views.sql` and update its SQL to create `account_views` with the adapter-required `view_id VARCHAR(255)` primary key, populated with the account `user_id` as UUID text.
2. Update the migration's JSONB indexes to target the renamed table and new account-view key.
3. Remove barber-profile projection trigger/function creation from `20261213000001_barber_discovery_profiles.sql`; `barber_profiles` remains the normalized write-side source.
4. Update every Rust view-repository table name, type alias, projection type and SQL query to `AccountView` / `account_views`.
5. Refactor barber discovery and follow validation as described above.
6. Recreate the current development database and apply the complete migration sequence from an empty database. Do not attempt to preserve test/demo rows in the old `user_views` table.
7. Do not apply this destructive reset approach to any shared, staging or production database containing valuable data. Such an environment requires a separate data-preserving migration plan.

There is currently no migration runner in the inspected server setup; migration application is documented as manual and ordered. Update local setup instructions so developers know the renamed migration requires recreating the development schema.

## 8. Compatibility and regression acceptance criteria

The internal Rust type, SQL table and repository names may change. Existing user-visible behavior and stable API contracts must not regress.

Verify at minimum:

### Account and client profile
- Registration creates/updates one `account_views` row keyed by `user_id`.
- Email verification updates the same row.
- Client profile initialization updates the same row.
- Avatar replacement/removal projection works.
- Style preference append and projection work.
- Client profile retrieval works after reload.
- Follow/unfollow still persists, projects and restores the same followed IDs.

### Barber functionality
- A barber with `barber_id != user_id` has a separate `barber_profiles` row and no duplicate account-view row keyed by `barber_id`.
- Discovery returns the same published barbers, nearest location and distance behavior as before.
- Follower counts still derive from account views.
- Follow-target validation resolves the barber by `barber_id`, not by account-view key.
- Self-follow, duplicate follow, missing profile and unfollow semantics remain correct.

### Auth and compatibility
- Existing auth response fields needed by the client remain present and accurate.
- Barber capability is derived from the canonical ownership association.
- Login defaults to Client and workspace switching checks ownership.
- Refresh rotation preserves active workspace; logout and token revocation remain intact.
- Legacy event payloads deserialize/replay even if their former projection field is no longer retained.

### Database
- A clean database applies all migrations in order.
- The renamed migration does not create `user_views`.
- No barber-profile trigger writes into `account_views`.
- Foreign keys, indexes and unique ownership constraints are present.
- Existing current client/discovery flows pass integration tests.

## 9. Explicit non-goals

- No full CQRS/event-store rewrite.
- No generic JSONB table for every business entity.
- No duplicate barber profile in the account view.
- No new barber view projection until query/performance evidence justifies it.
- No migration path to preserve unimportant local development rows.
- No relaxation of API/auth/behavioral compatibility merely because the development database can be reset.
