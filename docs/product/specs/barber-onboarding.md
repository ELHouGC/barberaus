# Become a Barber — V1

**Status:** Client-first ownership, multiple barbershop affiliations, and combined shop/mobile work modes are confirmed product direction. This is a design specification; no implementation or schema change is included in this PR.
**Scope:** Account ownership, barbershop affiliations and branches, mobile/home-visit coverage, location selection, barber profile publication, and the boundary to future barber tools.

## 1. Confirmed product rules

- Every account starts with the client experience. Signup does not ask users to choose an account type.
- Becoming a barber adds a capability to the existing account. It does not create a second account or remove client capabilities.
- A completed barber profile is published immediately after the user submits it.
- Public publication does not mean identity, qualifications, or legal credentials have been verified. No verification badge or pre-publication legal gate is part of this early phase.
- A barber can join **multiple barbershops** and can also offer **home visits**. These work arrangements are combinable, not mutually exclusive.
- A barber who only visits clients does not need to create or join a barbershop.
- For shop-based work, the barber selects the specific branch(es) where they work. Membership in a shop does not imply working at every branch.
- When creating a barbershop, its creator must place its first branch at an exact physical location using an interactive map. Additional branches use the same location-selection flow.
- Mobile/home-visit coverage is defined by selecting the towns/communes the barber serves. The customer's exact destination is supplied for an appointment later; it is not a barber work location.
- GPS can provide an initial map position, but does not prove that a business operates there. A branch/location is only added after explicit user confirmation and successful submission.
- Barber specialties are selected from a predefined catalogue. They are not the same thing as services.
- Services, custom service creation, prices, durations, and branch-specific service availability are a separate future feature, not a mandatory onboarding step.

## 2. Existing implementation foundation and gaps

The merged discovery implementation (PR #17) already provides:

- `barber_profiles` with a stable `barber_id`, optional unique `user_id`, public profile fields, `specialties`, and `is_listed`.
- A database trigger that projects public barber data into `user_views.barber_profile`, keyed by the stable `barber_id`.
- Existing PostGIS `locations` and `barber_location_assignments` tables, including `is_primary`.
- Discovery and follow operations that use the same `barber_id`.

However, the current directory model has **no first-class barbershop entity**:

- `barber_profiles.business_name` is only a string; it cannot represent a shared shop identity, ownership, membership, or shop-level branches.
- `barber_location_assignments` attaches a location directly to a barber. It does not say which barbershop owns a branch or whether a barber is authorized to work at that branch.
- The current schema therefore cannot correctly model multiple barbers belonging to multiple shops, shared branches, or separate shop and mobile work arrangements.

Do not treat `business_name` as a substitute for a barbershop entity, and do not duplicate shop addresses independently for every barber.

The auth model also has an existing mismatch to address before onboarding:

- `user_credentials.is_barber_profile_active` is returned as account state.
- The auth session helper currently uses that boolean to choose the initial JWT `active_profile` (`BARBER` or `CLIENT`).
- Separately, `UserAccountAggregate` has `has_barber_profile` and an `EnableBarberProfile` command/event, but no current onboarding workflow creates and owns a `barber_profiles` row.

Account capability and active workspace are different concepts and must not be represented by the same boolean.

## 3. Proposed ownership and work-arrangement model

### Account and barber identities

- `user_id` remains the account identity.
- `barber_id` remains the public barber identity and must be generated independently.
- A self-created barber profile is associated with its authenticated owner through `barber_profiles.user_id`.
- The existing unique constraint on `barber_profiles.user_id` supports at most one owned barber profile per account in V1.
- A client profile continues to exist unchanged. Adding barber capability must not replace or mutate client profile data.

### Barbershop and membership

A barbershop is a shared business/workplace identity, not a field copied into each barber profile. It can have multiple barbers and multiple physical branches.

Proposed conceptual records (exact table names/columns are not yet a committed schema):

- **Barbershop:** stable `shop_id`, public name and business presentation, creator/owner account, publication/status metadata.
- **Barbershop membership:** associates an owned barber profile/account with a shop and a role/status (for example owner, manager, barber; invited, pending, active, rejected).
- **Barbershop branch:** associates one physical branch with a barbershop and one canonical PostGIS location.
- **Barber branch assignment:** associates a barber with the specific branch(es) of a shop where that barber actually works.
- **Mobile service coverage:** associates a barber with one or more towns/communes where they accept home visits.

A barber can have active memberships in multiple shops and can simultaneously have mobile service coverage. Do not encode these as a single exclusive `work_mode` enum. The data model must support multiple active arrangements.

Use foreign keys and constraints so assignments cannot attach a barber to a branch of a shop they do not belong to. Keep a single canonical location record for each physical branch; do not duplicate coordinates in barber profile rows.

### Join an existing barbershop

- Search for a shop by name/location and inspect its public profile and branches.
- A barber may join more than one shop. Each membership is an independent relationship with its own role and lifecycle state.
- The shop must authorize each membership. A user must not be able to attach themselves to any shop merely by selecting its name.
- The exact authorization mechanism is still pending a product/technical decision: invitation, join request with owner approval, or another controlled method.
- Once membership is active, the barber selects the branch(es) where they work from that shop's existing branches.
- The barber cannot create or edit shop branches unless their shop role grants that permission.

### Create a new barbershop

- Collect the shop's public identity and presentation separately from the barber's personal profile.
- The creator becomes the initial shop owner.
- Creating the shop includes registering its first branch at an exact physical location using the interactive map picker. A shop may then have additional branches, each with its own confirmed location.
- The creator assigns their own barber profile to the branch(es) where they personally work. Shop ownership alone must not silently imply an assignment to every branch.
- Shop creation, first-branch creation, owner membership, barber profile creation and branch assignment must have a clear transaction/lifecycle boundary. Do not leave an orphaned public shop if the barber profile submission fails.

### Mobile / home visits

- “At clients' places” is a separate way of serving customers, not a synonym for having no shop or a mutually exclusive employment status.
- The barber selects the towns/communes they serve. Multiple towns/communes can be selected.
- Do not ask the barber to enter their own home address as a service location.
- A customer's exact home or other destination is collected for the appointment later. It should not be exposed as the barber's public address.
- A barber may configure mobile coverage alone or alongside one or more shop affiliations.
- Store coverage against stable administrative-area identifiers where possible, rather than persisting only free-text town names. The authoritative commune/town dataset and import process still need to be selected.

### Existing manually provisioned barber profiles

Some directory records have `user_id IS NULL` because they were created before the barber had a Barberaus account.

For V1, self-onboarding creates a new owned profile; it does **not** let a user claim an existing unowned directory record. Do not match or attach records by display name, business name, or guessed contact details. A secure account-claim flow can be designed separately.

### Source of truth

The recommended source of truth for “this account owns a barber profile” is the existence of `barber_profiles.user_id = authenticated_user_id`.

The legacy `is_barber_profile_active` flag and `UserAccountAggregate.has_barber_profile` projection must not become independent ownership records. During implementation, either derive compatibility response fields from the ownership association or maintain them through one explicit, tested consistency mechanism. Do not perform an uncoordinated SQL write plus a separate CQRS event and assume they are atomic.

### Active workspace

- The user may have both client and barber capabilities.
- `active_profile` in the session/JWT represents the workspace currently selected for that session; it is not proof of ownership.
- Recommended behavior: successful login defaults to `CLIENT`, including for users who also own a barber profile.
- An explicit “Switch to Barber Profile” action must verify that the authenticated account owns a barber profile before issuing or changing the session context to `BARBER`.
- Switching back to `CLIENT` must remain possible without changing either profile.

## 4. Proposed onboarding journey

The flow should describe **how the barber serves customers**, not present every possible address as a generic “work location”.

1. **Introduction** — explain that the existing client account gains barber capability.
2. **Barber public profile** — personal public display name and barber presentation. Keep this distinct from the shop's business identity.
3. **Specialties** — choose multiple standardized capabilities from the predefined catalogue.
4. **How do you work?** — allow the barber to select either or both:
   - **At barbershops** — join one or more existing shops, or create a new shop.
   - **At clients' places (home visits)** — select the towns/communes they serve.
5. **Configure selected arrangements:**
   - For each existing shop, wait for authorized membership, then select the branch(es) where the barber actually works.
   - For a new shop, collect its business identity, create its first branch using the exact map picker, and allow additional branches to be added through the same picker.
   - For home visits, select one or more towns/communes from a structured list. Do not ask for the barber's home address.
   - A barber who chooses both arrangements completes both configurations.
6. **Preview** — preview the barber profile and the ways customers can reach/book them, without exposing private addresses.
7. **Publish** — after explicit final submission, immediately publish the completed barber profile. Do not imply that the shop or barber has passed identity/legal verification.

At least one valid customer-service arrangement is required for publication: an authorized shop branch assignment, mobile service coverage, or both.

### Exact shop-branch location interaction

Use a map picker when creating the first branch of a new shop and when adding any subsequent branch.

1. Let the user search for a place, use current GPS as an initial position, or navigate the map manually.
2. Display a candidate marker that the user can move precisely by tapping the map or dragging the marker.
3. Resolve and display the address for review. The address is descriptive; the selected coordinates are the authoritative physical pin.
4. Require an explicit confirmation action before the branch is added to the pending shop setup.
5. Let the user review the branch name/address and adjust the pin before final submission.
6. Persist the confirmed point as the canonical PostGIS location for that branch. Do not create a duplicate location per barber.
7. Repeat the flow for any additional branch, subject to the user's shop role.

The marker should represent the actual customer arrival point for the shop (ideally its entrance), not merely the center of a town or an unverified GPS reading. Do not insert a branch merely because the map was tapped or GPS permission was granted.

### Mobile service-area interaction

- Let the barber select multiple towns/communes from a searchable, structured list.
- Prefer stable administrative-area IDs in persistence; labels are localized presentation.
- The exact customer address is collected only when an appointment is requested/created, not during barber onboarding.

## 5. Profile submission and publication boundary

The recommended profile submission is an authenticated operation after all required onboarding decisions are complete.

- The authenticated account ID comes only from `AuthContext`; the client must not submit an owner `user_id` or `barber_id`.
- The server generates a new `barber_id`.
- The request contains barber public profile details, canonical specialty keys, zero or more authorized shop affiliations with the branch assignments for each, and zero or more mobile service-area IDs.
- The request must configure at least one valid service arrangement: one or more authorized shop branch assignments, one or more mobile service areas, or both.
- For shop creation, validate and persist the shop, its first confirmed branch/location, owner membership, barber profile, and barber-branch assignments within a transaction or a deliberately designed recoverable workflow.
- For joining an existing shop, validate active membership and selected branch assignments server-side; never trust client-supplied shop/branch ownership.
- For mobile coverage, validate each selected area ID against the supported administrative-area catalogue.
- Coordinates must be finite WGS84 values within latitude/longitude bounds. PostGIS point construction uses longitude first, latitude second.
- The barber profile is listed (`is_listed = TRUE`) only after successful final submission, consistent with immediate barber-profile publication.
- A second create attempt for an account that already owns a profile must not create another profile; return a conflict and let the client load the existing profile.
- Ratings and availability remain nullable. Do not invent either value.

Illustrative request shape only; this is not yet a committed API contract:

~~~json
{
  "display_name": "Public barber name",
  "specialties": ["skin_fade", "beard_trim"],
  "shop_affiliations": [
    {
      "mode": "join",
      "shop_id": "existing-shop-id",
      "work_branch_ids": ["branch-id"]
    }
  ],
  "mobile_service_area_ids": ["commune-id"]
}
~~~

For the create path, the request would contain shop public details and one or more proposed branches with confirmed coordinates instead of an existing `shop_id`. The server must determine allowed operations from the authenticated account and shop membership, not from a client-supplied role.

The current `barber_profiles.business_name` may remain as a compatibility/display field during migration, but it must not be the canonical shop record.

## 6. Specialties versus services

Specialties are standardized capabilities used for public barber discovery and filtering. V1 uses a predefined catalogue with canonical keys and multiple selection.

Services are barber-owned offerings that customers may eventually book or purchase. The later service-management feature should support both suggested templates and barber-created custom services, each with its own name, description, price, duration, and (eventually) branch availability.

Do not add service prices or durations to the current barber onboarding. Do not model specialties as bookable services.

## 7. Implementation sequence

The exact routes, tables and persistence adapters must be finalized against existing server conventions before coding.

### B1 — Capability, ownership, and session context

- Define the canonical “has barber profile” query from `barber_profiles.user_id`.
- Separate that capability from session `active_profile`.
- Ensure login starts in the client workspace.
- Add an explicit, ownership-checked workspace-switch operation.
- Preserve compatibility with the current client auth payload while migrating the legacy boolean safely.

### B2 — Barbershop, membership, branch, and mobile coverage design

- Finalize the shop, membership, branch and barber-branch-assignment relationships. Support multiple shop memberships per barber.
- Define mobile service-area persistence using stable commune/town identifiers.
- Decide the V1 join authorization mechanism.
- Define shop creation ownership and branch-management permissions.
- Define how a profile with shop work, mobile work, or both is represented without a mutually exclusive work-mode enum.
- Design transaction boundaries and integration with existing `barber_profiles` and PostGIS `locations`; do not add an unrelated parallel location system.
- Select the administrative-area dataset for town/commune coverage.

### B3 — Create and publish the barber profile

- Add request DTO validation, application services, repository ports and PostgreSQL adapters.
- Support multiple authorized existing-shop memberships, creating a new shop, mobile coverage, or any valid combination.
- Persist the profile, shop affiliations, confirmed branch locations/assignments and mobile service areas consistently.
- Enforce one owned profile per account, valid membership, valid branch assignments, valid area IDs and primary-branch constraints.
- Set `is_listed = TRUE` only after successful final submission.
- Test rollback/recovery, duplicate creation, ownership, join authorization, invalid specialties/coordinates, branch constraints, mobile-area validation and discovery projection.

### B4 — Vue onboarding and map picker

- Build the screens using the existing Vue 3, TypeScript, Pinia, router, transport and i18n architecture.
- Replace the generic “Work locations” step with “How do you work?” and allow shop work and home visits to be selected together.
- Support multiple shop affiliations and branch selection per shop.
- Implement searchable town/commune selection for home-visit coverage.
- For shop branches, **Leaflet is the recommended initial map UI library**: it is a lightweight, mobile-friendly 2D map library and avoids making WebGL a requirement for the map picker. Validate it in the actual Tauri Android/iOS WebViews before committing the dependency.
- Keep the map library separate from the map-tile provider. Leaflet renders the map; it does not provide map data or guarantee tile hosting. Use a configurable OSM-derived tile provider or a self-hosted source with appropriate usage terms, visible attribution and caching behavior. Do not treat the public OpenStreetMap tile server as a guaranteed production tile API.
- Use the existing Nominatim integration for place search/reverse geocoding, subject to the deployed endpoint's capacity and usage terms. Nominatim is a geocoder, not the map-tile source.
- Keep candidate GPS/map positions transient until explicit confirmation and final submission.
- Do not use Figma Make's React, mock data, API code, state management or persistence.

### B5 — Barber workspace and profile management

This is a separate milestone after onboarding/publication. It includes profile editing, shop membership management, authorized branch management and mobile coverage editing. Services, booking, payments, scheduling, reviews and identity verification remain separate future features.

## 8. Pending contract details

- **Join authorization:** invitation, join request/owner approval, or another controlled method.
- **Shop roles:** exact owner/manager/barber permissions for membership, branch creation/editing and barber-to-branch assignment.
- **Administrative areas:** choose and validate the authoritative towns/communes dataset and its update/import process.
- **Map tiles:** select a production tile provider/self-hosting arrangement and verify its licensing, attribution, caching and commercial-use terms. Leaflet is a recommendation, not an installed dependency or verified device integration yet.
- **Shop publication:** PR #18 confirms immediate publication of the completed barber profile. Whether a newly created shop itself has a separate public listing/lifecycle needs an explicit decision.
- **Profile image:** decide whether V1 reuses the saved client avatar, offers a separate barber-profile image upload, or supports both. Do not silently assume an image is mandatory.

The following are now confirmed and should not be reopened as unresolved questions: multiple shop memberships per barber; shop work and home visits may be combined; mobile coverage is selected by towns/communes; a mobile-only barber does not need a shop.

## 9. Acceptance boundaries

The initial Become a Barber mission is complete when an existing client can create one owned public barber profile, configure one or more authorized shop memberships and branch assignments, configure mobile service coverage, or configure both; confirm exact shop-branch locations where applicable; publish immediately; retain the client capability; and explicitly switch workspace without account duplication.

It does not include service menus, pricing, durations, booking, schedules, payment, reviews, staff management, legal verification, or self-claiming older unowned directory records.
