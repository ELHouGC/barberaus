# Specification — Haircut Catalog and Client Preferences

**Status:** Existing UI and server catalog are mockups. Database schema and end-to-end persistence are proposed, not implemented or approved yet.

## 1. What exists today

- The server exposes a public GET /api/v1/style-photos route, but its catalog is defined by hardcoded Rust constants in StylePhotoCatalogService.
- The client has a separate hardcoded catalog in OnboardingStyleDnaView.vue.
- The two catalogs are not a shared source of truth. In particular, the frontend's all-category IDs do not match the backend resolver's IDs.
- The protected PUT /api/v1/me/style-preferences endpoint accepts photo IDs, resolves them using the same hardcoded server constants, then writes only semantic tags through CQRS.
- The active client does not call either the catalog endpoint or the preference-save endpoint.
- The client only holds selected photo IDs in in-memory Pinia state.
- The profile projection stores semantic tags, not the original photo IDs. Exact selected cards therefore cannot be restored.
- The existing domain command appends tags. The UI supports deselection, but there is no persisted remove/replace behavior.
- No database schema, repository or seed data exists for the haircut photo catalog itself.

Consequently, the current catalog is mock data on both sides, not a persisted backend catalog or a complete client preference implementation.

## 2. Goals

1. Make PostgreSQL the source of truth for catalog content and ordering.
2. Make the API the only catalog source consumed by the client.
3. Persist exact selected photo IDs for each client.
4. Preserve semantic style tags derived from those selected photos for future recommendation/filtering use.
5. Restore exact selected cards after logout/app restart.
6. Support deselection/editing without append-only accumulation.
7. Preserve compatibility with existing event and user-view data.

## 3. Proposed relational catalog schema

The catalog is reference data, separate from client-specific preference events.

### haircut_style_photos

| Column | Proposed type | Purpose |
|---|---|---|
| photo_id | TEXT PRIMARY KEY | Stable public identifier such as a reviewed slug |
| image_url | TEXT NOT NULL | Approved image delivery URL |
| alt_text | JSONB NOT NULL | Localized alternative text, initially en/fr |
| is_active | BOOLEAN NOT NULL DEFAULT TRUE | Hide retired catalog entries without deleting referenced IDs |
| sort_order | INTEGER NOT NULL DEFAULT 0 | Default display order |
| created_at | TIMESTAMPTZ NOT NULL | Creation time |
| updated_at | TIMESTAMPTZ NOT NULL | Last metadata update |

### haircut_style_collections

| Column | Proposed type | Purpose |
|---|---|---|
| collection_key | TEXT PRIMARY KEY | Stable key such as gents, ladies, all |
| display_name | JSONB NOT NULL | Localized collection title |
| is_active | BOOLEAN NOT NULL DEFAULT TRUE | Enable/disable a collection |
| sort_order | INTEGER NOT NULL DEFAULT 0 | Tab/order display |
| created_at | TIMESTAMPTZ NOT NULL | Creation time |
| updated_at | TIMESTAMPTZ NOT NULL | Last metadata update |

### haircut_style_photo_collections

| Column | Proposed type | Purpose |
|---|---|---|
| photo_id | TEXT REFERENCES haircut_style_photos | Catalog photo |
| collection_key | TEXT REFERENCES haircut_style_collections | Collection membership |
| sort_order | INTEGER NOT NULL DEFAULT 0 | Position within this collection |

Primary key: (photo_id, collection_key). Add an index for collection_key + sort_order. This permits one photo to appear in multiple collections without duplicate photo identities.

### haircut_style_tags

| Column | Proposed type | Purpose |
|---|---|---|
| tag_key | TEXT PRIMARY KEY | Stable semantic key, e.g. fade, taper, curly |
| display_name | JSONB NOT NULL | Optional localized label |
| is_active | BOOLEAN NOT NULL DEFAULT TRUE | Retire tags safely |

### haircut_style_photo_tags

| Column | Proposed type | Purpose |
|---|---|---|
| photo_id | TEXT REFERENCES haircut_style_photos | Catalog photo |
| tag_key | TEXT REFERENCES haircut_style_tags | Semantic tag |

Primary key: (photo_id, tag_key). This preserves the current many-to-many mapping between photos and semantic tags, but makes it data-backed rather than hardcoded.

## 4. Proposed client preference persistence

Keep the existing CQRS/event-sourcing boundary. The catalog is relational reference data; client selections are user-owned domain state.

### Aggregate

Add selected_style_photo_ids to ClientProfileAggregate while retaining selected_styles as the derived semantic tags. Exact key names may be normalized during implementation, but API and persisted field names must be documented together.

### Event and command

Introduce a new versioned replacement event, conceptually:

- StylePreferencesReplaced
- selected_style_photo_ids: the exact catalog keys chosen by the user;
- selected_styles: the normalized unique semantic tags resolved from the catalog;
- updated_at.

The command validates each selected photo ID against the catalog repository, resolves its tags, and replaces the complete current selection. Keep the older StylePreferencesUpdated append event readable for historical replay; do not rewrite old event payloads in place.

### Projection

Add selected_style_photo_ids to ClientProfileViewSection and project both exact selected IDs and semantic tags into user_views. Add backward-compatible defaults so existing JSONB view payloads deserialize.

Old historical events contain only semantic tags. Those tags cannot be reversed into exact card IDs because multiple cards can map to the same tags. Preserve legacy tags, leave legacy selected photo IDs empty, and do not guess which cards were chosen.

Do not add a separate client_style_preferences write table in parallel with CQRS unless a later scale/query requirement explicitly justifies a projection table. Avoid two competing sources of truth.

## 5. Proposed API/client contract

### Catalog read

GET /api/v1/style-photos?category={collection_key}

Return only active catalog entries, ordered by the collection's order, with stable photo ID, image URL, localized alt text, and optionally normalized semantic tags.

The existing route can retain its URL if compatibility permits, but its source must become the database repository. API error and response envelopes must match existing conventions.

### Save preferences

PUT /api/v1/me/style-preferences

Recommended request meaning: replace the full selected set, not append. PUT should reflect complete-state replacement semantics. Validate all IDs in one request and reject the whole request if any ID is unknown or inactive. The response should include both selected photo IDs and derived semantic tags.

### Read preferences

The authenticated client-profile read response should include:
- selected_style_photo_ids;
- selected_styles (semantic tags).

This needs to be coordinated with open profile-restore PR #2 before that PR is treated as the complete profile contract.

### Client behavior

- Remove hardcoded photo arrays from the active style screen.
- Load collections and catalog entries through a typed API client.
- Keep draft selections distinct from persisted selections until save succeeds.
- On profile restore, hydrate exact selected IDs into the UI.
- On save, report success only after the API confirms persistence.
- Support loading, empty, error, retry, selection removal and account-switch cases.
- If a legacy profile has tags but no photo IDs, do not fabricate selected cards.

## 6. Decisions required before migration

| Decision | Recommended starting point | Status |
|---|---|---|
| Meaning of all | Preserve current curated collection until explicitly changed | Pending |
| Selection min/max | Decide based on actual UX; do not infer the current "3" UI rule as approved policy | Pending |
| Empty selection | Allow clearing preferences unless the product owner wants preferences mandatory | Pending |
| Edit semantics | Replace the full selection on PUT | Proposed |
| Ordering | Preserve selection order only if the UI/product needs it; otherwise treat IDs as a set and define deterministic ordering | Pending |
| Asset ownership | Use verified/licensed Barberaus assets; do not assume demo Unsplash URLs are final | Pending |
| Admin editing | Seed/maintain catalog through controlled data seed for first release; admin UI is later scope | Proposed |

## 7. Implementation and verification sequence

1. Confirm pending decisions and schema.
2. Add ordered SQL migrations for catalog tables, indexes, constraints and initial seed records.
3. Add a catalog repository port and PostgreSQL adapter; replace static Rust catalog constants.
4. Add versioned CQRS replacement event/command and project exact IDs + semantic tags.
5. Update read API/profile DTO to expose persisted selections.
6. Update client transport/types/store/style screen to consume and persist the backend catalog.
7. Test catalog filtering/order/active state, invalid IDs, duplicate IDs, replacement/clear behavior, event replay, old payload compatibility, profile restore and account isolation.
8. Run server tests and client build locally; test a real PostgreSQL migration against a clean DB and an existing DB with old event/view payloads.

## 8. Acceptance criteria

- [ ] Catalog content and collection ordering are loaded from PostgreSQL.
- [ ] One stable photo ID is used consistently in catalog, UI, save request, events and profile response.
- [ ] The active client has no duplicate hardcoded catalog source.
- [ ] Exact selected photo IDs and derived tags persist in CQRS/event-store and projection.
- [ ] Editing/removing a selection truly replaces persisted state.
- [ ] Old event and JSONB view data remain readable.
- [ ] Legacy semantic tags are not reverse-mapped into invented photo selections.
- [ ] Preferences restore after app restart and account switching.
- [ ] Tests, migration results and client build are reported with exact local evidence.

This specification is a design proposal, not authorization to implement the migration before the pending decisions are confirmed.
