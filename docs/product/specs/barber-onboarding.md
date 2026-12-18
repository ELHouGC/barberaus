# Become a Barber — V1

**Status:** Client-first ownership, multiple barbershop affiliations, and combined shop/mobile work modes are confirmed product direction. This is a design specification; no implementation or schema change is included in this PR.
**Scope:** Account ownership, barbershop affiliations and branches, mobile/home-visit coverage, location selection, barber profile publication, and the boundary to future barber tools.

## 1. Confirmed product rules

- Every account starts with the client experience. Signup does not ask users to choose an account type.
- Becoming a barber adds a capability to the existing account. It does not create a second account or remove client capabilities.
- Initial barber onboarding creates the barber capability and a minimal public profile; work arrangements are deliberately excluded from this initial flow.
- The initial profile is published after explicit submission. Publication is distinct from being locally discoverable or bookable: those capabilities have their own explicit readiness requirements.
- Public publication does not mean identity, qualifications, or legal credentials have been verified. No verification badge or pre-publication legal gate is part of this early phase.
- A barber can join **multiple barbershops** and can also offer **home visits**. These work arrangements are combinable, not mutually exclusive.
- A barber who only visits clients does not need to create or join a barbershop.
- Shop affiliations, branch assignments and mobile service areas are added after initial onboarding through a progressive profile-completion experience.
- For shop-based work, the barber selects the specific branch(es) where they work. Membership in a shop does not imply working at every branch.
- When creating a barbershop, its creator must place its first branch at an exact physical location using an interactive map. Additional branches use the same location-selection flow.
- Mobile/home-visit coverage is defined by selecting the towns/communes the barber serves. The customer's exact destination is supplied for an appointment later; it is not a barber work location.
- GPS can provide an initial map position, but does not prove that a business operates there. A branch/location is only added after explicit user confirmation and successful submission.
- Barber specialties are selected from a predefined catalogue. They are not the same thing as services.
- Services, custom service creation, prices, durations, and branch-specific service availability are a separate future feature, not a mandatory initial-onboarding step.
- Profile-completion percentage is a guidance/progress metric. It must not replace explicit domain readiness rules or be used as a universal percentage gate.

## 2. Existing implementation foundation and gaps

The merged discovery implementation (PR #17) already provides:

- `barber_profiles` with a stable `barber_id`, optional unique `user_id`, public profile fields, `specialties`, and `is_listed`.
- The normalized `barber_profiles` table as the public barber-profile source, keyed by `barber_id`. PR #21 removed the mixed barber projection; discovery now reads barber data from this table.
- Existing PostGIS `locations` and `barber_location_assignments` tables, including `is_primary`.
- Discovery and follow operations that use the same `barber_id`.

However, the current directory model has **no first-class barbershop entity**:

- `barber_profiles.business_name` is only a string; it cannot represent a shared shop identity, ownership, membership, or shop-level branches.
- `barber_location_assignments` attaches a location directly to a barber. It does not say which barbershop owns a branch or whether a barber is authorized to work at that branch.
- The current schema therefore cannot correctly model multiple barbers belonging to multiple shops, shared branches, or separate shop and mobile work arrangements.

Do not treat `business_name` as a substitute for a barbershop entity, and do not duplicate shop addresses independently for every barber.

B1 has started resolving this mismatch:

- `user_credentials.is_barber_profile_active` is retired after the discovery-profile migration's one-time local backfill.
- Barber capability is resolved from `barber_profiles.user_id`; a manually provisioned profile with `user_id IS NULL` is not owned by a client account.
- Signup verification and login open the `CLIENT` workspace by default. JWT and Redis refresh-session state carry `active_workspace` independently of capability.
- Auth responses expose `has_barber_profile` from the canonical ownership query. The legacy `BarberProfileEnabled` event remains readable for event replay but is no longer projected as an account capability flag.

The protected `POST /auth/session/workspace` operation is implemented in PR #22. It allows switching to `CLIENT` for any authenticated account, checks `barber_profiles.user_id` before switching to `BARBER`, verifies the refresh credential belongs to the current account/workspace, and atomically replaces the session while revoking the old access token. Barber workspace screens/navigation remain part of the later client slice.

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

The source of truth for “this account owns a barber profile” is the existence of `barber_profiles.user_id = authenticated_user_id`.

B1 has removed `user_credentials.is_barber_profile_active` after the discovery migration's one-time backfill. The legacy `BarberProfileEnabled` event remains readable for old event streams, but is not projected as an ownership flag and is not used for authorization. The account-scoped `AccountView` contains identity and client-profile state only.

The auth response derives `has_barber_profile` from the canonical ownership query. The JWT and Redis refresh metadata carry `active_workspace` separately; successful login and verification default to `CLIENT`, and refresh preserves the stored workspace.

Do not perform an uncoordinated SQL write plus a separate CQRS event and assume they are atomic.

### Active workspace

- The user may have both client and barber capabilities.
- `active_workspace` in the JWT and Redis refresh metadata represents the workspace currently selected for that session; it is not proof of ownership.
- Recommended behavior: successful login defaults to `CLIENT`, including for users who also own a barber profile.
- An explicit “Switch to Barber Profile” action must verify that the authenticated account owns a barber profile before issuing or changing the session context to `BARBER`.
- Switching back to `CLIENT` must remain possible without changing either profile.

## 4. Initial onboarding and progressive profile completion

### Initial onboarding: create the barber profile, not the entire business setup

Initial onboarding must remain short. It should not ask the user to choose a work mode, join/create a shop, select branches, define mobile coverage, configure services, or set working hours.

Proposed initial journey:

1. **Become a Barber introduction** — explain that barber capability is added to the existing client account.
2. **Basic public profile** — collect the minimum personal barber identity (at least a public display name).
3. **Specialties** — select at least one standardized specialty from the predefined catalogue.
4. **Review and create** — show the basic profile summary and let the user submit.
5. **Barber profile created** — create one owned barber profile, enable the barber capability, and preserve the client capability.

A profile image and longer biography may improve profile strength, but must not block initial account conversion unless a later product decision explicitly makes them mandatory.

Do not put shop membership, map location, mobile coverage, services, prices or scheduling into this initial sequence.

### After onboarding: progressive profile completion

After the profile is created, the Barber workspace should present a profile-completion panel inspired by freelance marketplaces: a percentage, a short explanation of why completion matters, and a checklist of actionable sections. Each checklist item links directly to the relevant setup screen.

The user can leave and return; progress is saved as each section is completed. The percentage is recalculated as underlying profile data changes.

Candidate checklist sections:

| Section | Completion evidence | Product effect |
|---|---|---|
| Basic profile | Profile photo (if chosen), professional headline/title, concise bio and other agreed public identity fields | Improves public profile presentation |
| Expertise | At least one standardized specialty; later, experience and portfolio evidence if we add those concepts | Supports discovery/filtering |
| Barbershop affiliations | At least one active authorized membership and branch assignment for each shop the barber says they work at | Enables shop-based local discovery |
| Home visits | At least one selected supported town/commune in which the barber accepts visits | Enables mobile-service discovery in that area |
| Services | One or more active services with duration, price/currency and applicable shop branch or mobile applicability | Future booking readiness |
| Availability | Valid working hours and exceptions | Future booking readiness |

The shop and home-visit sections are independent and can both be completed. A barber may complete either one first. The barber may also add several shops and several towns/communes over time.

Only sections and fields that are actually available in the released product version should participate in the displayed percentage. Do not penalize users for services, schedules, verification or portfolio features that have not shipped. Version the scoring rules so the percentage remains explainable when the checklist evolves.

### Percentage is not authorization

The completion percentage is an advisory progress measure, not a security or business-rule boundary. Do not use a rule such as “70% means discoverable” unless a separate product decision explicitly defines and justifies it.

Use explicit server-side readiness conditions instead:

- **Profile created:** minimum initial profile data is valid and the profile is owned by the authenticated account.
- **Published:** the user explicitly submitted the minimum barber profile. This remains distinct from verification.
- **Locally discoverable:** the public profile is listed and has at least one valid customer-service access path: an active assigned shop branch, a mobile service area, or both. Existing nearby discovery needs a location to return a result; mobile-area discovery will need a future query path.
- **Bookable:** future state, requiring at least one active service and valid availability, plus an eligible delivery arrangement. A completion percentage alone must never make a barber bookable.

A mobile-only barber does not need a shop. A shop-only barber does not need mobile coverage. A barber choosing both can be discovered through both routes.

If a published profile has no configured work arrangement yet, keep the profile and barber capability; show an actionable completion prompt. Do not invent a location or force a shop affiliation. It should not appear in local discovery until a valid discoverability path exists.

### Completion-score implementation guidance

Do not add a manually editable `completion_percentage` source-of-truth column to `barber_profiles`.

Prefer a server-side completion calculator that evaluates the normalized profile and arrangement records against a versioned checklist definition. Return the result in the Barber Profile API/read model, for example:

- `completion_percentage`
- `completion_version`
- `completed_sections`
- `pending_sections`
- `readiness` (profile-created, published, discoverable, and later bookable)

The initial completion implementation should calculate the percentage from canonical profile and arrangement data. Do not store it in the account-scoped `account_views` payload or as a manually maintained field on `barber_profiles`. A dedicated barber-profile projection may cache it later only if measured query cost justifies that additional read model. Readiness must be calculated independently from score.

PR #21 completed this boundary refactor: `AccountView` is stored in `account_views` and contains identity/client-profile data keyed by the authenticated `user_id`; public barber fields are queried from normalized `barber_profiles` by `barber_id`. Keep this separation when adding shops, branches and mobile coverage. The current development database can be reset, but existing application behavior and API contracts must remain compatible.

Do not finalize numeric weights until the actual V1 fields and screens are agreed. Use transparent category weights rather than awarding many points for trivial fields. The API should return section-level completion so the client can explain the score rather than show a mysterious number.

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
- The exact customer address is collected only when an appointment is requested/created, not during barber profile completion.

## 5. Initial profile creation and later profile updates

Initial profile creation is an authenticated operation after the minimum onboarding steps are complete. It does **not** require shop affiliation or mobile coverage.

- The authenticated account ID comes only from `AuthContext`; the client must not submit an owner `user_id` or `barber_id`.
- The server generates a new `barber_id`.
- The initial request contains the minimum public barber identity and canonical specialty keys. It does not contain work modes, shop affiliations, branch assignments, mobile service areas, services or schedules.
- Require a nonblank public display name and at least one valid specialty for initial profile creation. Do not require a profile image unless explicitly decided.
- The barber profile is published (`is_listed = TRUE`) only after successful explicit initial submission, preserving the immediate-publication decision. Publication does not imply verification.
- A published profile without a configured customer-service arrangement remains owned and published, but is not locally discoverable until a valid shop-branch assignment or mobile service area is configured.
- A second create attempt for an account that already owns a profile must not create another profile; return a conflict and let the client load the existing profile.
- Ratings and availability remain nullable. Do not invent either value.

Work arrangements are configured later through authenticated profile-completion operations:

- For shop creation, validate and persist the shop, its first confirmed branch/location, owner membership and barber-branch assignment in a transaction or deliberately designed recoverable workflow.
- For joining an existing shop, validate membership authorization and selected branch assignments server-side; never trust client-supplied shop/branch ownership.
- For mobile coverage, validate each selected area ID against the supported administrative-area catalogue.
- Coordinates must be finite WGS84 values within latitude/longitude bounds. PostGIS point construction uses longitude first, latitude second.
- Each shop membership and its branch assignments are saved independently, so a barber can add more shops later without recreating the barber profile.
- Mobile service areas are managed independently from shop memberships; the barber can add or remove coverage later.

Illustrative initial profile request only; this is not yet a committed API contract:

~~~json
{
  "display_name": "Public barber name",
  "specialties": ["skin_fade", "beard_trim"]
}
~~~

Illustrative later arrangement operations are separate requests (not part of initial profile creation):

- Create a shop with its first confirmed branch and creator-owner membership.
- Request membership in an existing shop, then activate membership only after the shop's authorization process completes.
- Add or remove branch assignments under an active membership.
- Add or remove mobile service-area IDs.

The current `barber_profiles.business_name` may remain as a compatibility/display field during migration, but it must not be the canonical shop record.

## 6. Specialties versus services

Specialties are standardized capabilities used for public barber discovery and filtering. V1 uses a predefined catalogue with canonical keys and multiple selection.

Services are barber-owned offerings that customers may eventually book or purchase. The later service-management feature should support both suggested templates and barber-created custom services, each with its own name, description, price, duration, and (eventually) branch availability.

Do not add service prices or durations to the current barber onboarding. Do not model specialties as bookable services.

## 7. Implementation sequence

The exact routes, tables and persistence adapters must be finalized against existing server conventions before coding.

### B1 — Capability, ownership, and session context

**First slice implemented on PR #22; local verification pending:**

- Resolve the canonical capability from `barber_profiles.user_id` and expose `has_barber_profile` in the auth/session response.
- Keep capability separate from the typed `active_workspace` session value.
- Default login and email-verification sessions to `CLIENT`.
- Retire `user_credentials.is_barber_profile_active` after its one-time discovery-profile backfill.
- Preserve the selected workspace during refresh rotation and re-resolve capability from normalized ownership.

**Workspace switching implemented on PR #22; full local/E2E verification is intentionally deferred until the barber onboarding path is available:**

- `POST /auth/session/workspace` accepts `CLIENT` or `BARBER`.
- `AuthContext` supplies the account ID and current workspace; no owner ID is accepted from the client.
- Switching to `BARBER` requires the canonical ownership query; switching to `CLIENT` is always allowed.
- The refresh credential must match the authenticated account and current workspace.
- A Redis Lua operation atomically consumes the old refresh credential, stores the new workspace session and blacklists the old access token.
- The client auth transport/store can request the switch and replace its in-memory session from the response.

### B2 — Barbershop, membership, branch, mobile coverage and completion rules

- Finalize the shop, membership, branch and barber-branch-assignment relationships. Support multiple shop memberships per barber.
- Define mobile service-area persistence using stable commune/town identifiers.
- Decide the V1 join authorization mechanism.
- Define shop creation ownership and branch-management permissions.
- Define discoverability readiness independently from profile-completion percentage.
- Design transaction boundaries and integration with existing `barber_profiles` and PostGIS `locations`; do not add an unrelated parallel location system.
- Select the administrative-area dataset for town/commune coverage.
- Inventory the profile fields that actually ship in V1 and define a transparent, versioned completion checklist. Do not choose arbitrary weights before that inventory.

### B3 — Minimal barber profile creation and publication



**Initial backend implementation is in draft PR #23; local verification is deferred until the Vue onboarding flow is integrated.**



- Add authenticated application/API operation; derive owner identity from `AuthContext`.

- Generate a new stable `barber_id` independently in PostgreSQL.

- Require a nonblank public display name and at least one unique active specialty key from the `barber_specialties` catalogue.

- Create and publish the profile (`is_listed = TRUE`) only after explicit submission.

- Keep rating and availability NULL, and do not require or create an image, business name, shop, branch, mobile area, service or schedule.

- Enforce one owned profile per account through the unique `barber_profiles.user_id` constraint; concurrent duplicate submissions return a conflict.

- Provide an authenticated read operation for the current account's owned profile and a catalogue endpoint for available specialties.

- Preserve client capability; no `EnableBarberProfile` event or parallel capability flag is written.

- The initial specialty seed is a starter V1 catalogue: `haircutting`, `fades_and_tapers`, `beard_grooming`, `hair_styling`, `hair_coloring` and `hair_design`. Its labels and coverage can be reviewed as product data; profile creation accepts only active catalogue keys.

- Focused application tests cover required data, duplicate specialty selection, unsupported keys and successful published profile creation. Repository/HTTP/database and Android E2E verification remain part of the consolidated onboarding checkpoint.

### B4 — Progressive profile completion and work arrangements

- Add profile-completion read model/API with percentage, version, completed/pending sections and explicit readiness flags.
- Add authenticated operations to create a shop, request/join existing shops, assign branches and manage mobile coverage.
- Persist multiple authorized shop memberships, shop-owned branches, barber-branch assignments and mobile coverage consistently.
- Ensure a profile without a valid service arrangement remains published but is not returned by local discovery.
- Support Leaflet map-picker integration for exact branch placement after Android/iOS WebView verification.
- Test authorization, branch constraints, location confirmation, mobile-area validation, score recalculation and readiness transitions.

### B5 — Vue progressive completion experience

- Keep initial Become a Barber onboarding short: introduction, basic public identity, specialties, review and create.
- After creation, show a profile-strength percentage with actionable section checklist and direct navigation to each completion task.
- Let barbers add one or more shop affiliations and mobile coverage independently, in either order.
- Do not force a user to finish every checklist item before leaving the screen or using the Barber workspace.
- Show explicit explanations when a feature is unavailable because its readiness requirements are not met (for example, not discoverable before adding a service area or assigned shop branch).

### B6 — Barber workspace and profile management

This is a separate milestone after profile creation/completion foundations. It includes profile editing, shop membership management, authorized branch management and mobile coverage editing. Services, booking, payments, scheduling, reviews and identity verification remain separate future features.

## 8. Reprioritized delivery note — reservations first

After the initial owned barber-profile onboarding is integrated, reservations and the supporting service/availability foundations take priority over community sharing.

The existing B2 work-arrangement model remains a prerequisite, but implement the minimum shop/branch and mobile-coverage capabilities needed for a valid reservation path. Service management, schedule/availability, and the reservation lifecycle are specified separately in [Reservations and Appointments](reservations-and-booking.md).

Do not make a full profile-completion percentage/checklist a prerequisite for booking. Calculate explicit bookability from the selected service, an eligible delivery arrangement, valid schedule, and actual capacity. The completion score is guidance only.

Community sharing (portfolio posts, client photo sharing, social feed, interactions, and moderation) is deferred. See [Community and Sharing](community-sharing.md). Do not build it ahead of the reservation journey.

## 9. Pending contract details

- **Join authorization:** invitation, join request/owner approval, or another controlled method.
- **Shop roles:** exact owner/manager/barber permissions for membership, branch creation/editing and barber-to-branch assignment.
- **Administrative areas:** choose and validate the authoritative towns/communes dataset and its update/import process.
- **Completion checklist and weights:** agree the exact V1 fields and category weights after the V1 profile-field inventory. The percentage is guidance, not a publication/discovery/booking gate.
- **Map tiles:** select a production tile provider/self-hosting arrangement and verify its licensing, attribution, caching and commercial-use terms. Leaflet is a recommendation, not an installed dependency or verified device integration yet.
- **Shop publication:** PR #18 confirms immediate publication of the completed barber profile. Whether a newly created shop itself has a separate public listing/lifecycle needs an explicit decision.
- **Profile image:** decide whether V1 reuses the saved client avatar, offers a separate barber-profile image upload, or supports both. Do not silently assume an image is mandatory.

The following are now confirmed and should not be reopened as unresolved questions: multiple shop memberships per barber; shop work and home visits may be combined; mobile coverage is selected by towns/communes; a mobile-only barber does not need a shop.

## 10. Acceptance boundaries

The initial Become a Barber mission is complete when an existing client can create one owned public barber profile, configure one or more authorized shop memberships and branch assignments, configure mobile service coverage, or configure both; confirm exact shop-branch locations where applicable; publish immediately; retain the client capability; and explicitly switch workspace without account duplication.

It does not include service menus, pricing, durations, booking, schedules, payment, reviews, staff management, legal verification, or self-claiming older unowned directory records.
