# Specification — Client Profile

**Status:** Draft requirements; current persistence implementation is partial.

## Purpose

Maintain a durable client profile that can be restored on another app launch and used by later grooming discovery experiences.

## Current implementation observations

- Account verification triggers a saga that initializes a client profile.
- Client profile behavior is represented by a domain aggregate and events.
- Avatar update is exposed through an authenticated API.
- Avatar URL and crop metadata are recorded through the client profile flow.
- A profile read endpoint is not currently registered in the inspected router.
- The client does not restore persisted profile data/avatar after login.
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

The current signup API accepts full name, date of birth, and gender. Avatar URL/crop metadata and haircut preference data have their own flows. Whether all of these belong in a single profile response must be verified.

## Pending decisions

- Which fields are required and which may be absent.
- Whether a client can change date of birth or gender.
- Profile visibility and privacy rules.
- Account deletion and data-retention behavior.
- Whether profile completeness gates onboarding completion.
