# Specification — Haircut Preferences

**Status:** Backend catalog/save API exists; end-to-end client integration is incomplete.

## Current implementation

The server README documents:
- A public style-photo catalog endpoint with category selection (gents, ladies, or all).
- A protected endpoint that accepts selected style-photo IDs.
- Server validation for missing, duplicate, and unknown IDs.
- Normalization of selected IDs into style tags.
- A projection test that currently has a README-reported duplicate-value failure.

The client currently uses a local catalog and stores selected IDs in onboarding state. It does not call the server catalog or preference-save endpoint. The client README states that the UI currently requires three selections, but this minimum is not yet confirmed as an approved product rule.

## V1 expectations

- Load selectable styles from the server catalog.
- Display appropriate loading, empty, and error states.
- Submit only catalog identifiers accepted by the server.
- Persist selected preferences.
- Restore selections from the persisted profile.
- Make replace-versus-append semantics explicit and consistent across API, domain, and UI.

## Pending product decisions

- Minimum and maximum selection count.
- Whether users can select across categories.
- Whether selection represents inspiration, an explicit desired service, or both.
- Whether saved preferences can be empty.
- Whether a user can reorder or prioritize preferences.
