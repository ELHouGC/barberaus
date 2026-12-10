# Specification — Client Profile

**Status:** Draft requirements; current persistence implementation is partial.

## Purpose

Maintain a durable client profile that can be restored on another app launch and used by later grooming discovery experiences.

## Current implementation observations

- Account verification triggers a saga that initializes a client profile.
- Client profile behavior is represented by a domain aggregate and events.
- Avatar update is exposed through an authenticated API.
- Avatar URL and crop metadata are recorded through the client profile flow.
- The authenticated `GET /api/v1/me/profile` read path is implemented in the current feature branch.
- The response exposes initialization state, avatar URL/crop coordinates, and semantic selected-style tags from the client-profile projection.
- The client profile store requests this view after session restoration, login, and email verification.
- The onboarding store restores the saved avatar but preserves an unsaved local avatar draft.
- The user view is a JSONB projection.

## V1 expectations

- Retrieve the authenticated client's own persisted profile.
- Derive ownership from authenticated server context.
- Return only profile fields already persisted and approved for client exposure.
- Restore profile state after session refresh.
- Distinguish a missing profile from a transport/server failure.
- Preserve unsaved local onboarding drafts during profile hydration.
- Keep profile commands and events within the existing CQRS/domain flow.

## Fields

Do not assume the registration fields are the complete profile schema. Inspect current DTOs, aggregates, events, projection, and migrations before defining the read response.

The current signup API accepts full name, date of birth, and gender; those identity fields are not added to this client-profile response. The response is limited to fields from the client-profile projection.

The avatar URL and crop coordinates are persisted together. The projection stores `selected_styles` as semantic tags after resolving the submitted photo IDs. The mapping is many-to-many, so the original selected photo IDs cannot be reconstructed reliably. The client keeps returned tags separate from its local selected-card IDs; no reverse mapping is guessed.

The projection also contains city, search radius, and onboarding-completion fields, but current code initializes them to defaults and has no corresponding update events. They are not treated as user-entered persisted settings in this read contract.

## Pending decisions

- Which fields are required and which may be absent.
- Whether a client can change date of birth or gender.
- Profile visibility and privacy rules.
- Account deletion and data-retention behavior.
- Whether profile completeness gates onboarding completion.
