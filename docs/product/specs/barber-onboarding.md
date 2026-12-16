# Become a Barber — V1

**Status:** Client-first and immediate barber publication are confirmed. The onboarding must include a barbershop affiliation choice before work locations are selected. Detailed shop membership and persistence contracts below are proposed for implementation review.  
**Scope:** Account ownership, barbershop affiliation, barber work locations, profile publication, and the boundary to future barber tools.

## 1. Confirmed product rules

- Every account starts with the client experience. Signup does not ask users to choose an account type.
- Becoming a barber adds a capability to the existing account. It does not create a second account or remove client capabilities.
- A completed barber profile is published immediately after the user submits it.
- Public publication does not mean identity, qualifications, or legal credentials have been verified. No verification badge or pre-publication legal gate is part of this early phase.
- Barber onboarding must let the user choose to **join an existing barbershop or create a new barbershop before selecting work locations/branches**.
- Client discovery coordinates remain transient. Confirmed barber work locations are saved as part of the barber/barbershop setup.
- GPS can position a map marker, but does not prove that a business operates at that point. A branch/location is only added after explicit user confirmation and successful submission.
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
- The current schema therefore cannot correctly model “join an existing shop” versus “create a shop”, especially when multiple barbers share one shop and its branches.

Do not treat `business_name` as a substitute for a barbershop entity, and do not duplicate shop addresses independently for every barber.

The auth model also has an existing mismatch to address before onboarding:

- `user_credentials.is_barber_profile_active` is returned as account state.
- The auth session helper currently uses that boolean to choose the initial JWT `active_profile` (`BARBER` or `CLIENT`).
- Separately, `UserAccountAggregate` has `has_barber_profile` and an `EnableBarberProfile` command/event, but no current onboarding workflow creates and owns a `barber_profiles` row.

Account capability and active workspace are different concepts and must not be represented by the same boolean.

## 3. Proposed ownership and affiliation model

### Account and barber identities

- `user_id` remains the account identity.
- `barber_id` remains the public barber identity and must be generated independently.
- A self-created barber profile is associated with its authenticated owner through `barber_profiles.user_id`.
- The existing unique constraint on `barber_profiles.user_id` supports at most one owned barber profile per account in V1.
- A client profile continues to exist unchanged. Adding barber capability must not replace or mutate client profile data.

### Barbershop is a separate entity

A barbershop is a shared business/workplace identity, not a field copied into each barber profile. It can have multiple barbers and multiple physical branches.

Proposed conceptual records (exact table names/columns are not yet a committed schema):

- **Barbershop:** stable `shop_id`, public name and business presentation, creator/owner account, publication/status metadata.
- **Barbershop membership:** associates an owned barber profile/account with a shop and a role/status (for example owner, manager, barber; invited, pending, active, rejected).
- **Barbershop branch:** associates one physical location with a barbershop. A shop can have multiple branches.
- **Barber branch assignment:** associates a barber with the shop branch(es) where that barber actually works. A shop having a branch does not automatically mean every member works there.

Use foreign keys and constraints so assignments cannot attach a barber to a branch of a shop they do not belong to. Keep a single canonical location record for each branch; do not duplicate coordinates in barber profile rows.

The first version may limit the onboarding UI to one barbershop selection, but the data model should not make multiple barbers sharing a shop or a shop having multiple branches difficult.

### Join versus create

The onboarding must present two clear paths before the work-location step:

**Join an existing barbershop**
- Search for a shop by name/location and inspect its public profile and branches.
- Select the shop the barber works with.
- The shop must authorize membership. A user must not be able to attach themselves to any shop merely by selecting its name.
- The exact authorization mechanism is still pending a product/technical decision: invitation, join request with owner approval, or another controlled method.
- Once membership is active, the barber selects the branch(es) where they work from the shop's existing branches. The barber cannot create or edit shop branches unless their shop role grants that permission.

**Create a new barbershop**
- Collect the shop's public identity and presentation separately from the barber's personal profile.
- The creator becomes the initial shop owner.
- The creator can register the shop's branches in the following location step, then assign their own barber profile to the branch(es) where they work.
- Shop creation and barber profile publication must have a clear transaction/lifecycle boundary. Do not leave an orphaned public shop if the barber profile submission fails.

**Independent barber option — proposed, pending product confirmation**
- Consider a third option, “I work independently”, so a mobile/freelance barber is not forced to invent a barbershop or join an unrelated one.
- If accepted, an independent barber's confirmed work locations can be associated directly with the barber profile through a clearly modelled independent-location relationship.
- Do not silently assume this third path is approved. Confirm the product choice before implementing it.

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

The shop affiliation decision must come **before** selecting work locations. Proposed screen order:

1. **Introduction** — explain that the existing client account gains barber capability.
2. **Barber public profile** — personal public display name and barber presentation. Keep this distinct from the shop's business identity.
3. **Specialties** — choose multiple standardized capabilities from the predefined catalogue.
4. **Barbershop affiliation** — search and join an existing shop, or create a new shop. The independent-barber path remains a pending product choice.
5. **Work locations / branches** — after the affiliation choice:
   - For an existing shop, show its registered branches and let the barber choose the branch(es) where they work.
   - For a newly created shop, let its owner add one or more branches on the map.
   - Use GPS, place search, or map selection to position a candidate marker; resolve and display the address; require explicit confirmation before adding the branch.
   - A shop member cannot create/edit branch records unless their shop role authorizes it.
   - If the independent path is approved, let the barber add independent work locations without creating a shop.
6. **Preview** — preview the barber profile with its shop affiliation and selected work locations, where applicable.
7. **Publish** — after explicit final submission, immediately publish the completed barber profile. Do not imply that the shop or barber has passed identity/legal verification.

### Branch/location interaction details

1. The user searches for a place, taps the map, or uses current GPS to position a candidate marker.
2. GPS positions the marker at the device's current coordinates; it does not prove that a business operates there.
3. The app resolves and displays the address for review.
4. The user can adjust the marker and must explicitly confirm the location.
5. The location appears in the appropriate shop branch list (or independent work-location list if that path is approved).
6. The user can repeat the process for additional branches/locations, edit/remove pending entries when authorized, and designate the shop's primary branch.
7. The barber selects the branches where they personally work; this assignment is separate from the shop's complete branch list.

Do not insert a branch merely because the map was tapped or GPS permission was granted.

## 5. Profile submission and publication boundary

The recommended profile submission is an authenticated operation after all required onboarding decisions are complete.

- The authenticated account ID comes only from `AuthContext`; the client must not submit an owner `user_id` or `barber_id`.
- The server generates a new `barber_id`.
- The request contains barber public profile details, canonical specialty keys, the chosen shop-affiliation path, and authorized work-location assignments.
- For shop creation, validate and persist the shop, its branches, membership/ownership, barber profile, and barber-branch assignments within a transaction or a deliberately designed recoverable workflow.
- For joining an existing shop, validate active membership and the selected branch assignments server-side; never trust client-supplied shop/branch ownership.
- At least one confirmed work location is required unless the product explicitly decides to permit location-free/remote barbers.
- Exactly one primary branch is required for a newly created shop that has branches. A barber's own primary work branch must be valid among their assigned branches.
- Coordinates must be finite WGS84 values within latitude/longitude bounds. PostGIS point construction uses longitude first, latitude second.
- The barber profile is listed (`is_listed = TRUE`) only after successful final submission, consistent with immediate barber-profile publication.
- A second create attempt for an account that already owns a profile must not create another profile; return a conflict and let the client load the existing profile.
- Ratings and availability remain nullable. Do not invent either value.

Illustrative request shape only; this is not yet a committed API contract:

~~~json
{
  "display_name": "Public barber name",
  "specialties": ["skin_fade", "beard_trim"],
  "shop_affiliation": {
    "mode": "join",
    "shop_id": "existing-shop-id"
  },
  "work_branch_ids": ["branch-id"]
}
~~~

For the create path, the request would contain the shop's public details and proposed branches instead of an existing `shop_id`. The server must determine allowed operations from the authenticated account and shop membership, not from a client-supplied role.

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

### B2 — Barbershop and branch domain design

- Finalize the shop, membership, branch and barber-branch-assignment relationships.
- Decide the V1 join authorization mechanism.
- Decide whether the independent-barber path is included.
- Decide whether one barber can belong to multiple shops in V1.
- Define shop creation ownership and branch-management permissions.
- Design transaction boundaries and integration with existing `barber_profiles` and PostGIS `locations`; do not add an unrelated parallel location system.

### B3 — Create and publish the barber profile

- Add request DTO validation, application services, repository ports and PostgreSQL adapters.
- Support joining an authorized existing shop or creating a new shop.
- Persist the profile, affiliation and authorized branch assignments consistently.
- Enforce one owned profile per account, valid membership, valid branch assignments and primary-branch constraints.
- Set `is_listed = TRUE` only after successful final submission.
- Test rollback/recovery, duplicate creation, ownership, join authorization, invalid specialties/coordinates, branch constraints and discovery projection.

### B4 — Vue onboarding

- Build the screens using the existing Vue 3, TypeScript, Pinia, router, transport and i18n architecture.
- Implement the shop affiliation choice before branch/work-location selection.
- Use existing Nominatim and native location capabilities for map selection.
- Keep candidate GPS/map positions transient until explicit confirmation and final submission.
- Do not use Figma Make's React, mock data, API code, state management or persistence.

### B5 — Barber workspace and profile management

This is a separate milestone after onboarding/publication. It includes profile editing, shop membership management and authorized branch management. Services, booking, payments, scheduling, reviews and identity verification remain separate future features.

## 8. Pending contract details

- **Join authorization:** invitation, join request/owner approval, or another controlled method.
- **Independent barber:** whether a barber may onboard without joining or creating a shop.
- **Shop membership cardinality:** whether one barber can actively belong to multiple shops in V1.
- **Profile image:** decide whether V1 reuses the saved client avatar, offers a separate barber-profile image upload, or supports both. Do not silently assume an image is mandatory.
- **Shop publication:** PR #18 confirms immediate publication of the completed barber profile. Whether a newly created shop itself has a separate public listing/lifecycle needs an explicit decision; do not automatically infer it from the barber publication policy.

## 9. Acceptance boundaries

The initial Become a Barber mission is complete when an existing client can create one owned public barber profile, choose a valid shop-affiliation path, select at least one authorized confirmed work branch/location, publish immediately, retain the client capability, and explicitly switch workspace without account duplication.

It does not include service menus, pricing, durations, booking, schedules, payment, reviews, staff management, legal verification, or self-claiming older unowned directory records.
