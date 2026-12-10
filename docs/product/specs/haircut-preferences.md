# Specification — Haircut Catalog and Semantic Client Preferences

**Status:** The relational catalog design is accepted. The preference event contract is intentionally unchanged. Photos are illustrative examples; normalized semantic tags are the durable client preference.

## 1. Existing behavior

- The server exposes GET /api/v1/style-photos, but its catalog is currently hardcoded Rust data.
- The active client has a separate hardcoded catalog in OnboardingStyleDnaView.vue; the two lists are not a shared source of truth and their IDs drift.
- The protected preference endpoint accepts selected photo IDs, resolves them to semantic tags using the server's static catalog, and sends those tags through the existing CQRS command.
- The active client currently keeps selections only in Pinia and does not call the catalog or preference-save API.
- The existing client-profile event stores semantic selected_styles; it does not store photo IDs. This is intentional for the agreed model, not a missing exact-card persistence requirement.
- The current command appends new unique tags. The existing event and its payload must remain unchanged.

## 2. Design principle

**A haircut photo is an illustrative prompt for the user. The meaning represented by its semantic tags is the actual preference.**

The catalog needs stable photo records so the client can render consistent examples and the backend can resolve each example to its tag set. The user's durable profile preference is the normalized semantic tag set, not the identity of the illustration the user tapped.

Consequences:

- Catalog photo keys are request/catalog identifiers only; they are not persisted in the client profile.
- Multiple illustrative photos may map to the same semantic tag.
- A single photo may map to several tags, and tags may be shared across photos.
- Restoring preferences means restoring semantic tags. Do not reverse-map those tags to a guessed set of selected photos or visually preselect arbitrary examples.
- A later change to photo assets or collection ordering must not change the meaning of an already-persisted client preference.

## 3. Accepted relational catalog schema

The catalog is reference data maintained separately from per-client CQRS events.

### haircut_style_photos

| Column | Type | Purpose |
|---|---|---|
| photo_id | TEXT PRIMARY KEY | Stable public catalog key |
| image_url | TEXT NOT NULL | Illustrative image delivery URL/reference |
| alt_text | JSONB NOT NULL | Localized alternative text, initially en/fr |
| is_active | BOOLEAN NOT NULL DEFAULT TRUE | Retire an example without deleting tag history |
| sort_order | INTEGER NOT NULL DEFAULT 0 | Default display order |
| created_at | TIMESTAMPTZ NOT NULL | Creation time |
| updated_at | TIMESTAMPTZ NOT NULL | Last metadata update |

### haircut_style_collections

| Column | Type | Purpose |
|---|---|---|
| collection_key | TEXT PRIMARY KEY | Stable key, initially gents, ladies and all |
| display_name | JSONB NOT NULL | Localized collection title |
| is_active | BOOLEAN NOT NULL DEFAULT TRUE | Enable/disable collection |
| sort_order | INTEGER NOT NULL DEFAULT 0 | Tab/order |

### haircut_style_photo_collections

| Column | Type | Purpose |
|---|---|---|
| photo_id | TEXT REFERENCES haircut_style_photos | Catalog photo |
| collection_key | TEXT REFERENCES haircut_style_collections | Collection membership |
| sort_order | INTEGER NOT NULL DEFAULT 0 | Position within collection |

Primary key: (photo_id, collection_key). Add an index for collection_key, sort_order. One photo can appear in multiple collections without duplicate photo identities.

### haircut_style_tags

| Column | Type | Purpose |
|---|---|---|
| tag_key | TEXT PRIMARY KEY | Stable semantic key, e.g. fade, taper, curly |
| display_name | JSONB NOT NULL | Optional localized label |
| is_active | BOOLEAN NOT NULL DEFAULT TRUE | Retire tags safely |

### haircut_style_photo_tags

| Column | Type | Purpose |
|---|---|---|
| photo_id | TEXT REFERENCES haircut_style_photos | Illustrative catalog photo |
| tag_key | TEXT REFERENCES haircut_style_tags | Semantic meaning represented by the photo |

Primary key: (photo_id, tag_key). Preserve the many-to-many relationship and index both lookup directions as needed.

The seed is separate, reviewable data. Do not assume the current demo image URLs are approved production assets.

## 4. Client preference persistence — keep CQRS unchanged

Do **not** introduce a new event or change the existing event payload, aggregate state, event version, or projection contract as part of this work.

The existing domain flow remains:

1. Client selects illustrative photo cards in the onboarding UI. Selected photo keys exist only in transient UI/onboarding state.
2. Client submits those keys to the existing style-preferences API.
3. Backend validates that every key is active in the database-backed catalog.
4. Backend resolves all associated tag_key values from haircut_style_photo_tags, normalizes and deduplicates them.
5. Backend executes the existing AppendStylePreferences command.
6. The existing StylePreferencesUpdated { selected_styles, updated_at } event is emitted exactly as it is today, containing semantic tags only.
7. The existing projection restores selected_styles as the durable user preference.

The current append/deduplicate semantics are retained. Do not silently convert them into replacement semantics, add selected photo IDs to the aggregate or user_views, or add a second relational user-preference write table.

The selected photo IDs are not returned as durable preference state. A profile restore returns semantic tags only. If the client revisits the Style DNA screen, it may show the user's saved semantic tags as a summary, but must not claim that specific example photos were previously selected.

**Editing or removing already-persisted semantic tags is not solved by the current append event.** That requires a separately agreed domain change (for example, a removal or replacement semantic) and is outside this catalog implementation. During the initial onboarding interaction, users can add/remove card selections in local draft state before the one save operation.

## 5. API and client integration

### Catalog read

Keep the existing route if compatible:

GET /api/v1/style-photos?category={collection_key}

Return active catalog examples in collection order. Each entry should include:

- stable photo_id;
- image_url;
- localized alt_text;
- associated active semantic tag_keys.

Replace the Rust constants with a PostgreSQL catalog repository. The client must use this API rather than maintain its own photo arrays.

### Save semantic preferences

Keep the existing protected route and request shape compatible:

PUT /api/v1/me/style-preferences

Request: selected illustrative photo_id values. The server resolves tags using the database and invokes the existing append command. Response: the resulting semantic selected_styles only. Do not add photo IDs to the response as if they were saved user preference.

### Profile restore

The profile read contract should expose semantic selected_styles. No selected_style_photo_ids field is required. This keeps the profile contract aligned with what CQRS actually owns.

### Client behavior

- Load collection metadata and example cards through a typed catalog API.
- Keep draft card selection local until save succeeds.
- Submit selected catalog keys once when the user completes the Style DNA step.
- Show success only after the backend confirms the semantic tags were stored.
- Restore semantic tags after restart/account switch.
- Do not invent exact photo selections from tags.
- Handle loading, empty catalog, unavailable catalog, retry, inactive/unknown IDs and partial/network failure states.

## 6. Decisions deliberately not changed here

| Topic | Current treatment |
|---|---|
| Existing CQRS event | Keep StylePreferencesUpdated unchanged |
| Persisted preference | Semantic selected_styles only |
| Selected photo IDs | Transient onboarding input; not durable user preference |
| Append behavior | Preserve current unique-tag append behavior |
| Removing persisted tags | Separate future domain decision |
| Meaning of the All collection | Preserve current collection key; refine semantics only if required |
| Minimum number of cards | Current UI displays a three-card threshold; validate it as a product rule separately rather than changing domain semantics by assumption |
| Asset ownership/licensing | Review assets before seeding production catalog |
| Catalog maintenance | Controlled seed/data operation for initial release; no admin UI in this scope |

## 7. Implementation and verification sequence

1. Add ordered SQL migrations for catalog tables, constraints and indexes.
2. Add reviewable collection, photo and tag seed data.
3. Add a catalog repository and PostgreSQL adapter; replace the Rust static catalog source.
4. Keep the existing preference command/event/projection unchanged; change only the photo-to-tag resolver to query the repository.
5. Update the catalog GET response to include tags and connect the active client screen to it.
6. Connect the Style DNA save action to the existing preference API and hydrate semantic tags through profile restore.
7. Test collection ordering/active state, photo-tag mappings, unknown/inactive IDs, duplicate photo IDs, duplicate tag resolution, append/deduplication, event replay and legacy view compatibility.
8. Run server tests, client build, and migrations against both a clean database and an existing database. Record exact results.

## 8. Acceptance criteria

- [ ] Catalog content, collections, ordering and photo-to-tag mappings are read from PostgreSQL.
- [ ] The active client has no second hardcoded catalog source.
- [ ] Every selected illustrative photo resolves to its configured semantic tags.
- [ ] The emitted event remains the existing StylePreferencesUpdated event with the existing payload/version and semantic tags only.
- [ ] No photo IDs are added to the client-profile aggregate, event, projection or durable profile response.
- [ ] Semantic tags restore correctly after app restart and account switching.
- [ ] No arbitrary illustration is selected during preference restoration.
- [ ] Existing event streams and JSONB views remain readable.
- [ ] Tests, migration results and client build are reported with exact evidence.
