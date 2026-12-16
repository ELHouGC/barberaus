# Become a Barber — V1

**Status:** Product constraints confirmed; technical design below is proposed for implementation review.  
**Scope:** Account ownership, barber-profile publication, branches, and the boundary to future barber tools.

## 1. Confirmed product rules

- Every account starts with the client experience. Signup does not ask users to choose an account type.
- Becoming a barber adds a capability to the existing account. It does not create a second account or remove client capabilities.
- A completed barber profile is published immediately after the user submits it.
- Public publication does not mean identity, qualifications, or legal credentials have been verified. No verification badge or pre-publication legal gate is part of this early phase.
- The client’s discovery point remains transient. Barber branch locations, in contrast, are explicitly confirmed and saved as part of the public barber profile.
- Barber specialties are selected from a predefined catalogue. They are not the same thing as services.
- Services, custom service creation, prices, durations, and branch-specific service availability are a separate future feature, not a mandatory onboarding step.

## 2. Existing implementation foundation

The merged discovery implementation (PR #17) already provides:

- `barber_profiles` with a stable `barber_id`, optional unique `user_id`, public profile fields, `specialties`, and `is_listed`.
- A database trigger that projects public barber data into `user_views.barber_profile`, keyed by the stable `barber_id`.
- Existing PostGIS `locations` and `barber_location_assignments` tables, including `is_primary`.
- Discovery and follow operations that use the same `barber_id`.

Relevant existing code also exposes an important mismatch to address before building the flow:

- `user_credentials.is_barber_profile_active` is returned as account state.
- The auth session helper currently uses that boolean to choose the initial JWT `active_profile` (`BARBER` or `CLIENT`).
- Separately, `UserAccountAggregate` has `has_barber_profile` and an `EnableBarberProfile` command/event, but no current onboarding workflow creates and owns a `barber_profiles` row.

The account capability and the active workspace are different concepts. They should not be represented by the same boolean.

## 3. Proposed ownership model

### Account and barber identities

- `user_id` remains the account identity.
- `barber_id` remains the public barber identity and must be generated independently.
- A self-created barber profile is associated with its authenticated owner through `barber_profiles.user_id`.
- The existing unique constraint on `barber_profiles.user_id` supports at most one owned barber profile per account in V1.
- A client profile continues to exist unchanged. Adding barber capability must not replace or mutate client profile data.

### Existing manually provisioned profiles

Some directory records may have `user_id IS NULL` because they were created before the barber had a Barberaus account.

For V1, the self-onboarding flow creates a new owned profile; it does **not** let a user claim an existing unowned directory record. Do not match or attach records by display name, business name, or guessed contact details. A secure account-claim flow can be designed separately if needed.

### Source of truth

The recommended source of truth for “this account owns a barber profile” is the existence of `barber_profiles.user_id = authenticated_user_id`.

The legacy `is_barber_profile_active` flag and `UserAccountAggregate.has_barber_profile` projection must not become independent ownership records. During implementation, either derive compatibility response fields from the ownership association or maintain them through one explicit, tested consistency mechanism. Do not perform an uncoordinated SQL write plus a separate CQRS event and assume they are atomic.

### Active workspace

- The user may have both client and barber capabilities.
- `active_profile` in the session/JWT represents the workspace currently selected for that session; it is not proof of ownership.
- Recommended behavior: successful login defaults to `CLIENT`, including for users who also own a barber profile.
- An explicit “Switch to Barber Profile” action must verify that the authenticated account owns a barber profile before issuing or changing the session context to `BARBER`.
- Switching back to `CLIENT` must remain possible without changing either profile.

This separation is important because the current auth helper chooses `BARBER` at login based on `is_barber_profile_active`, which conflicts with the client-first landing experience once that field becomes true.

## 4. Profile submission and publication

The recommended first write API is a single authenticated submission after the user completes the onboarding screens.

Proposed contract:

- `POST /api/v1/me/barber-profile`
- The authenticated account ID comes only from `AuthContext`; the client must not submit an owner `user_id` or a `barber_id`.
- The server generates a new `barber_id`.
- The request contains public profile details, canonical specialty keys, and one or more confirmed branches.
- The server validates the full submission and persists the profile, locations, and branch assignments in one PostgreSQL transaction.
- At least one branch is required. Exactly one branch must be primary.
- Coordinates must be finite WGS84 values within latitude/longitude bounds. PostGIS point construction uses longitude first, latitude second.
- The new profile is listed (`is_listed = TRUE`) only as part of the successful final submission. There is no draft-publication review or identity-verification gate in V1.
- A second create attempt for an account that already owns a profile must not create a second profile; return a conflict and let the client load the existing profile.
- Profile and branch writes must not create a client location preference or persist the client's discovery point.

Suggested request shape (illustrative, not yet a committed API contract):

~~~json
{
  "display_name": "Public barber name",
  "business_name": "Studio name",
  "specialties": ["skin_fade", "beard_trim"],
  "branches": [
    {
      "name": "Main studio",
      "address": "Resolved public address",
      "latitude": 36.75,
      "longitude": 3.05,
      "is_primary": true
    }
  ]
}
~~~

The server must reject unknown specialty keys. Do not accept arbitrary free-text specialty labels in V1. The existing `specialties TEXT[]` field can store canonical keys initially; a normalized reference catalogue can be introduced with its own migration if needed.

Ratings and availability remain nullable. Do not invent either value during profile creation.

### Branch-location UX

Each branch is an explicit user-confirmed selection:

1. The barber searches for a place, taps the map, or uses current GPS to position the selection marker.
2. GPS positions the marker at the device's current coordinates; it does not prove that a business operates there.
3. The app resolves and displays the address for review.
4. The barber can adjust the marker and must explicitly confirm “Add this branch”.
5. The confirmed branch appears in the list. The barber can repeat the process for additional branches, edit/remove a pending branch, and select exactly one primary branch.
6. The final submission persists all confirmed branches with the profile.

Do not insert a branch merely because the map was tapped or GPS permission was granted.

## 5. Specialties versus services

Specialties are standardized capabilities used for public discovery and filtering. V1 uses a selectable predefined catalogue with canonical keys and multiple selection.

Services are barber-owned offerings that customers may eventually book or purchase. The later service-management feature should support both suggested templates and barber-created custom services, each with its own name, description, price, duration, and (eventually) branch availability.

Do not add service prices or durations to the current barber onboarding. Do not model specialties as bookable services.

## 6. API and implementation sequence

The exact routes and persistence adapter should be finalized against the existing server conventions before coding. The recommended sequence is:

### B1 — Capability, ownership, and session context

- Define the canonical “has barber profile” query from `barber_profiles.user_id`.
- Separate that capability from session `active_profile`.
- Ensure login starts in the client workspace.
- Add an explicit, ownership-checked workspace-switch operation.
- Preserve compatibility with the current client auth payload while migrating the legacy boolean safely.

### B2 — Create and publish a barber profile

- Add request DTO validation and an application-level create operation.
- Add a repository port and PostgreSQL implementation.
- Create the profile and all branches transactionally.
- Enforce one owned profile per account and exactly one primary branch.
- Return the new stable `barber_id` and the published profile.
- Add unit and database integration tests for ownership, duplicate creation, invalid specialties/coordinates, branch constraints, transaction rollback, and projection/discovery visibility.

### B3 — Vue onboarding

- Build the screens using the existing Vue 3, TypeScript, Pinia, router, transport and i18n architecture.
- Use the existing Nominatim and native location capabilities for the branch map.
- Keep GPS/manual point selection transient until the user confirms a branch and submits the completed profile.
- Do not use Figma Make's React, mock data, API code, state management, or persistence.

### B4 — Barber workspace and profile management

This is a separate milestone after account ownership and publication work. It includes profile editing and branch management. Services, booking, payments, scheduling, reviews, and identity verification remain separate future features.

## 7. Pending contract detail

The profile image source is not yet fixed: the implementation review must decide whether V1 reuses the saved client avatar, offers a separate barber-profile image upload, or supports both. Do not silently assume an image is mandatory.

## 8. Acceptance boundaries

The initial Become a Barber mission is complete when an existing client can create one owned public barber profile, add at least one confirmed branch, publish immediately, retain the client capability, and explicitly switch workspace without account duplication.

It does not include service menus, pricing, durations, booking, schedules, payment, reviews, staff, legal verification, or self-claiming older unowned directory records.
