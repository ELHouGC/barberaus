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
- **Barbershop membership:** associates an account with a shop and its membership lifecycle/status. Shop ownership and manager permissions are account-level shop authorities; a manager may also have a barber profile and independent branch assignments. Management authority is separate from whether that account's barber profile is assigned to a branch. Revoking manager permissions does not itself terminate the underlying shop membership.
- **Barbershop branch:** associates one physical branch with a barbershop and one canonical PostGIS location. Each branch has a unique internal `branch_id` and a **required public display name** (for example, “Downtown” or “Sidi Yahia”); the display name must be unique within its own shop, but need not be globally unique.
- **Barber branch assignment:** associates an owned barber profile with the specific branch(es) where that barber actually works. A barber may request an assignment, but it becomes active only after explicit approval by the shop owner or an authorized manager. Shop ownership or management does not imply a barber assignment.
- **Mobile service coverage:** associates a barber with one or more towns/communes where they accept home visits.

A barber can have active memberships in multiple shops and can simultaneously have mobile service coverage. Do not encode these as a single exclusive `work_mode` enum. The data model must support multiple active arrangements.

Use foreign keys and constraints so assignments cannot attach a barber to a branch of a shop they do not belong to. Keep a single canonical location record for each physical branch; do not duplicate coordinates in barber profile rows.

#### Future branch entitlements

- Design the branch model to support future plan-based branch limits; do not encode a permanent one-branch maximum in the schema or database constraints.
- Keep subscription/payment integration out of B2. The initial B2 implementation should create and manage branches without inventing subscription plans or charging logic.
- When monetization is introduced later, enforce branch-creation entitlements server-side through an application-level policy, rather than relying on client UI or a hard-coded database limit.
- A future downgrade must never delete branch records or their history automatically. If a shop has more branches than its new plan allows, prevent additional branch creation until it upgrades or brings its branch count within the allowance.
- The commercial packaging (free allowance, paid tiers, per-branch pricing, and treatment of already-existing branches after downgrade) remains a later product decision. Do not assume that excess branches are automatically hidden, disabled, or removed.

### Join an existing barbershop

- Search for a shop by name/location and inspect its public profile and branches.
- A barber may join more than one shop. Each membership is an independent relationship with its own role and lifecycle state.
- The shop must authorize each membership. A user must not be able to attach themselves to any shop merely by selecting its name.
- Both membership pathways are supported: a barber can request to join an existing shop, and a shop owner or authorized manager can invite a barber.
- A join request must be approved or rejected by the shop owner or an authorized manager. An invitation must be explicitly accepted or declined by the invited barber. A membership becomes active only after the applicable authorization and acceptance step is complete.
- A barber cannot create a membership merely by selecting a shop. The server validates the actor's authority and the membership lifecycle transition.
- Once membership is active, the barber may request assignment to one or more active branches where they work.
- Every barber-initiated branch assignment request requires approval or rejection by the shop owner or an authorized manager. A request remains pending until that decision; the barber cannot activate their own assignment. The barber may withdraw a pending request.
- Only an approved, active assignment counts for branch discoverability. Pending or rejected requests never make a barber eligible for discovery at that branch.
- The owner and authorized managers review assignment requests and manage active barber-to-branch assignments. They may remove an active branch assignment immediately, without a notice period or grace period. Removing an assignment does not by itself remove the barber's shop membership or affect assignments at other branches. If this was the branch's last eligible barber, the branch becomes hidden from discovery immediately under the branch eligibility rule. Record the actor, affected barber/branch/shop, action, and timestamp in an auditable history.
- The owner or an authorized manager may terminate a barber member's entire membership in that shop immediately, without a notice or grace period. The same termination workflow and notification rules apply regardless of whether the action is performed by the owner or a manager. This deactivates all of that barber's branch assignments within the shop at the same time. It does not affect the barber's profile, mobile coverage, or memberships/assignments in other shops. A manager may terminate a barber membership but cannot remove the owner or another manager; ownership cannot be removed outside the accepted ownership-transfer flow.
- Membership termination is a state transition, not a hard deletion. Retain the membership and its assignment history for audit purposes. Record the actor, affected member and shop, action, timestamp, and reason where supplied. Notify the affected barber and the shop owner/authorized managers (excluding the actor from redundant notifications) that the membership ended.
- A barber whose membership was terminated may rejoin the same shop later, but must follow the normal membership authorization flow again: a barber-initiated request requires owner/authorized-manager approval, while a shop-initiated invitation requires the barber's acceptance. Rejoining creates a new membership record/lifecycle; never reactivate or overwrite the terminated membership. Preserve the previous membership and branch-assignment history separately.
- **Voluntary departure:** a barber may leave a shop voluntarily at any time, except the sole owner must first complete the accepted ownership-transfer process. Leaving immediately terminates that shop membership and deactivates all branch assignments in that shop; it does not affect other shop memberships, the barber profile, or mobile coverage. After the termination succeeds, send a confirmation notification to the departing barber and notify the shop owner and authorized managers. The confirmation must identify the shop and confirm that membership and its branch assignments have ended. Retain the membership/assignment history as an auditable state transition, and allow later rejoining only through a new normal membership flow.
- Shop-membership notifications are separate from reservation notifications. When reservation functionality is introduced in B5, a barber's departure or loss of branch assignment must not silently cancel or alter existing reservations. Any affected reservations and their clients must receive their own reservation-specific notifications, and the reservation outcome (for example reassignment, cancellation, or another supported resolution) must follow the B5 reservation lifecycle rules. Do not implement reservation behavior as part of B2.
- **Manager appointment:** only the shop owner can invite an existing active shop member to receive manager permissions. The invitee must explicitly accept or decline; while the invitation is pending, no manager permissions are granted. On acceptance, manager permissions become active. The appointed manager may also work as a barber; branch assignments remain separate.
- **Manager revocation:** only the shop owner can revoke a manager's management permissions, effective immediately. Revocation does not terminate the person's underlying shop membership or remove any barber-to-branch assignments they hold. The former manager remains an ordinary shop member and may continue working as a barber where their assignments remain active. The revocation is recorded in the audit history.
- Managers may handle invitations and join requests, but cannot transfer ownership or appoint/revoke other managers.
- A barber member cannot create or edit shop branches.

### Shop identity and public profile

The initial shop profile is intentionally small and independent from individual barber profiles and physical branches:

- **Shop name:** required public identity. Names are not globally unique; different shops may share the same name. Each shop is distinguished by its immutable unique shop ID and contextual branch/location information in discovery.
- **Description:** optional.
- **Logo/profile image:** optional.
- **Cover image:** optional.
- **Contact information:** optional; exact supported contact channels and verification rules are not yet defined.
- **Branch addresses and map locations:** managed on separate branch records, not as a single shop-level address.

Do not make the optional presentation or contact fields prerequisites for creating the shop. The first confirmed physical branch and eligible barber remain separate publication requirements.

### Create a new barbershop

- Collect the shop's public identity and presentation separately from the barber's personal profile.
- The creator becomes the initial shop owner.
- Creating the shop includes registering its first branch at an exact physical location using the interactive map picker. A shop may then have additional branches, each with its own confirmed location.
- **Branch location confirmation:** every branch requires a precise map pin and an explicit confirmation by the owner or an authorized manager before it is saved. GPS may supply an initial map position; reverse geocoding may suggest an address label, but neither is accepted as proof of the business location. The user can adjust the pin and correct the address label manually before confirming.
- The creator assigns their own barber profile to the branch(es) where they personally work. Shop ownership alone must not silently imply an assignment to every branch.
- A shop starts as a private draft. It becomes published/discoverable only after its public identity and first confirmed branch are submitted and at least one eligible barber is assigned to that branch.
- For this initial publication requirement, an eligible/discoverable barber must have an active shop membership, an explicitly approved and active assignment to that branch, and a listed public barber profile. Pending or rejected assignment requests do not count. Merely being the shop owner/manager or having a membership without an approved branch assignment does not count.
- A shop may have additional branches after creation; each branch has its own confirmed physical location and explicit barber assignments.
- **Branch discoverability:** show a branch in public discovery only while at least one eligible barber is assigned to that specific branch. An eligible barber has an active membership in the shop, an explicitly approved and active assignment to that branch, and a listed public barber profile. Pending or rejected assignment requests do not count. An unstaffed branch remains stored and manageable for the shop owner/managers but is hidden from public discovery. When an assignment is approved and all eligibility conditions are met, the branch becomes discoverable automatically; when its last eligible barber is no longer eligible or assigned, it is hidden automatically.
- **Ordinary branch deactivation:** the shop owner may temporarily deactivate a branch without contacting Support. A deactivated branch is hidden from public discovery and cannot receive new barber-to-branch assignments. Existing branch, location, membership, assignment, and related records are retained; existing assignments do not make an inactive branch discoverable. The owner may reactivate the branch later. After reactivation, it becomes discoverable automatically only if the shop and branch visibility rules and eligible-barber requirements are satisfied. Deactivation is reversible and is not branch deletion.
- A shop is discoverable only through its currently discoverable branches. If no branch has an eligible barber, the shop is hidden from discovery while all shop and branch records remain intact. Owner-paused visibility or shop closure continues to override branch eligibility and hides the shop and all its branches.
- **Ownership transfer:** exactly one owner must exist at all times. The current owner may propose a transfer only to an existing active shop member and must select the former owner's resulting role (manager or barber) as part of the proposal. The proposed incoming owner must explicitly accept or decline. Until acceptance, the current owner retains all ownership and management permissions and no membership roles change. On acceptance, the system atomically makes the incoming member the sole owner and applies the selected role to the former owner. A declined or withdrawn proposal leaves the existing ownership unchanged. Ownership cannot be abandoned or disappear as a side effect of leaving the shop.
- **Shop closure:** closing a shop is distinct from pausing public visibility. The owner can close the shop; closure immediately removes it from discovery, disables new membership requests and invitations, and prevents new barber-to-branch assignments. Existing shop, branch, membership, assignment, and historical records are retained rather than deleted. The owner may reopen the shop later; reopening restores neither visibility nor discoverability automatically unless the owner-enabled visibility preference and all current eligibility requirements are satisfied.
- **Owner account deletion:** an account cannot be deleted while it remains the owner of a shop. For an active shop, the owner must first complete an accepted ownership transfer through the existing two-party transfer flow. A closed shop must go through a controlled Support-assisted ownership-transfer or closure/retention resolution before the owner's account can be deleted; this must not orphan shop ownership or bypass record-retention requirements. The exact Support workflow and handling of retained records remain to be specified. **B2 implementation boundary:** because the Support workflow requires a future Backoffice management system, B2 does not implement it. Account deletion remains blocked while the account owns a closed shop until that later Support-assisted process is available.
- **Non-owner account deletion:** when an account is deleted, all of its active memberships in shops where it is a manager or ordinary barber member are terminated as part of account deletion, and all branch assignments under those memberships are deactivated. Preserve the membership, assignment, and audit history as state-transition records rather than hard-deleting them. Notify each affected shop's remaining owner and authorized managers; do not send a redundant notification to the account being deleted. This cleanup rule does not define the separate disposition of the deleted account's barber profile or mobile-coverage data; those must follow the overall account-deletion and applicable retention policy. Personal-data handling for deleted-account references must follow the account-deletion and applicable retention policy. As part of the same account-deletion workflow, cancel every still-pending shop invitation, join request, manager invitation, and barber-to-branch assignment request in which the account is the requester, invitee, or intended assignee. Do not auto-accept or transfer these pending items to another account. Preserve their cancellation and audit history, and notify the other affected participant(s) that the request or invitation was cancelled because the account was deleted. Completed, accepted, rejected, or otherwise finalised items are not reopened or rewritten by this pending-item cleanup. Retained shop membership, branch-assignment, and audit history remains visible to that shop's owner and authorized managers. Wherever the deleted account appears in that shop's historical records, display the neutral label **“Deleted account”** instead of the person's identity; do not expose the deleted account's personal identity through those history views.
- After publication, the shop owner may pause or reactivate the shop's public visibility. This is an owner-controlled visibility preference; managers and barber members cannot change it.
- Effective public discoverability requires both owner-enabled visibility and the automatic eligibility conditions (including at least one eligible barber assigned to a branch). Pausing hides the shop even when eligible barbers remain. Reactivating it restores discovery only if the eligibility conditions are currently satisfied; otherwise it remains hidden until they are.
- The owner pause does not delete, archive, or otherwise mutate the shop, branches, memberships, assignments, or barber profiles.
- Shop creation, first-branch creation, owner membership, barber branch assignment and initial publication must have a clear transaction/lifecycle boundary. Do not leave an orphaned public shop if the required first-branch or eligible-barber setup fails.

### Mobile / home visits

- “At clients' places” is a separate way of serving customers, not a synonym for having no shop or a mutually exclusive employment status.
- The barber selects the towns/communes they serve. Multiple towns/communes can be selected.
- Do not ask the barber to enter their own home address as a service location.
- A customer's exact home or other destination is collected for the appointment later. It should not be exposed as the barber's public address.
- A barber may configure mobile coverage alone or alongside one or more shop affiliations.
- Store coverage against stable, country-neutral administrative-area identities rather than free-text town names. Reuse Nominatim/OSM object references (including element type and ID) as source identity and persist canonical boundary geometry in application PostGIS where needed. Retain country context and local administrative level/name metadata; do not assume every country uses the term “commune” or the same hierarchy. The selected development extract may be re-imported if it lacks suitable objects or geometry; it must not constrain worldwide product behavior.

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

### Branch deletion and support approval

- A shop owner or manager cannot directly hard-delete a branch from the product, regardless of whether the branch has historical references.
- The shop owner may submit a branch-deletion request to Barberaus Support, identifying the branch and giving a reason. A request submission alone never deletes the branch.
- **Only an explicitly accepted request by an authorized member of the Barberaus Support team may authorize branch deletion.** Rejected or pending requests leave the branch intact.
- Support may approve deletion even when the branch has historical references; the existence of history is not, by itself, an automatic rejection condition.
- An approved deletion must run through a controlled server-side workflow, not an unrestricted database cascade. The workflow must account for dependent historical records and preserve, detach, or otherwise handle them according to the applicable retention policy.
- Keep an audit record of the request, requester, affected shop/branch identifiers, stated reason, support decision-maker, decision timestamp, and deletion outcome. The audit trail must not be removed as part of deleting the branch.
- This is a product governance requirement, not a guarantee of legal compliance. The retention and deletion policy must be reviewed against applicable legal obligations before production use.
- **Implementation deferral:** the Support request/review workflow, Support authorization surface, and controlled deletion operation require the future Backoffice management system and are deferred beyond B2. B2 does not provide branch hard deletion or a Support request UI/API; ordinary owner-controlled branch deactivation is the supported B2 operation. The Support-approved deletion rule remains a future product requirement.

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
- Barberaus is designed for worldwide availability; mobile coverage must not be restricted to Algeria or to one country's administrative hierarchy. Resolve user-selected towns/communes or their local equivalents through the existing self-hosted Nominatim service and OpenStreetMap data. The current Algeria-only development import reflects local storage/compute capacity, not product scope. During B2 technical design, verify that the current import contains suitable OSM object references and boundary geometry; if it does not, re-import a larger or different regional extract that contains the needed objects. Keep the data model country-neutral and account for country-specific administrative levels and naming. Extend the existing adapter/DTO as needed; do not add a separate geocoder or administrative dataset by default.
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

Initial account capability and minimal barber-profile creation are already implemented in the open PR stack:

- **B1 — Capability, ownership, and session context:** PR #22.
- **Initial barber profile creation/onboarding:** PR #23, stacked on #22. This initial profile step is deliberately separate from the following B2–B5 product milestones.

The agreed next milestones are:

### B2 — Shops, memberships, branches, mobile coverage

- Add first-class shops and shop-owned branches.
- Support multiple authorized shop memberships for one barber.
- Require explicit barber-to-branch assignments; shop membership alone does not imply work at all branches.
- Support mobile/home-visit coverage using stable commune/town IDs.
- Allow shop and mobile arrangements together, or mobile-only operation.
- Reuse PostGIS `locations` as the canonical physical-location source and evolve `barber_location_assignments` based on an inspected migration plan.
- Decide the shop membership authorization lifecycle and branch-management permissions before implementation.
- Keep exact customer destination information out of public work-arrangement data.

B2 does not include service CRUD, schedules, availability slots, booking, payments, cancellations, or reviews.

### B3 — Service catalogue and barber-owned service management

- Design a suggested service catalogue separately from the specialty catalogue.
- Allow barbers to create/manage their actual service offerings.
- Define service name/description, price/currency, duration, active state, and delivery/branch applicability.
- Keep specialties non-bookable. Selecting a specialty does not create a customer service offering.

### B4 — Availability and schedules

- Define working schedules, exceptions, and any approved branch-opening constraints.
- Determine schedule ownership and applicability for shop and mobile work.
- Define the authoritative availability contract based on active services and real schedules.
- Do not use `barber_profiles.available` as a schedule or slot calculation.

### B5 — Booking workflow

- Design the client reservation flow using the work arrangements, service offerings, and availability delivered by B2–B4.
- Define provider-side reservation management as part of the same booking milestone.
- Decide booking lifecycle and conflict/idempotency behavior at B5; do not implement or pre-decide it during B2.

### Later

Payments, cancellations, reviews, and business analytics are later features. Community sharing is also deferred; see [Community and Sharing](community-sharing.md).

## 9. Pending contract details

- **Join authorization:** confirmed — support both barber-initiated join requests (approved/rejected by the shop owner or an authorized manager) and shop-initiated invitations (accepted/declined by the barber). Only completed authorization/acceptance transitions activate membership.
- **Shop roles and membership removal:** confirmed — exactly one owner. Only the owner can appoint a manager by inviting an existing active shop member; the invitee must accept before manager permissions activate. Only the owner can revoke manager permissions, immediately; revocation preserves the underlying membership and any barber branch assignments. Managers cannot appoint/revoke other managers, transfer ownership, or remove the owner. Managers can manage branches, invitations/join requests, and barber-to-branch assignment requests/active assignments. Barber members can request their own branch assignments and withdraw pending requests but cannot self-approve, manage shop membership, or manage branch records. Assignment activation requires owner/authorized-manager approval. Owners/managers can remove an active branch assignment immediately, without a grace period; this does not terminate shop membership or other branch assignments. The action is auditable. The owner or an authorized manager can also immediately terminate a barber member's entire membership in this shop, which deactivates all their assignments in this shop but leaves other shop memberships, barber profile, and mobile coverage unchanged. The same workflow applies regardless of whether the owner or a manager performs the removal. Managers cannot remove the owner or other managers; ownership changes only through accepted transfer. Membership termination is retained as an auditable state transition; the affected barber and shop management (excluding the actor from redundant notifications) are notified. A removed barber may rejoin only through the normal request/approval or invitation/acceptance flow, with a new membership record and the previous membership/assignment history preserved separately. These are account-level shop roles and are separate from actual barber branch assignments. Ownership transfer is a two-party proposal: the current owner selects an existing active member and the former owner's resulting role; the proposed owner must accept. Until acceptance, the current owner retains all permissions. Acceptance atomically changes the sole owner and former owner's role; decline/withdrawal changes nothing.
- **Owner account deletion:** confirmed — an account cannot be deleted while it owns a shop. An active shop requires an accepted ownership transfer first. A closed shop requires a controlled Support-assisted ownership-transfer or closure/retention resolution before account deletion; the precise Support workflow and retained-record handling remain to be defined.
- **Non-owner account deletion:** confirmed — account deletion terminates all active shop memberships held as a manager or ordinary barber member and deactivates every branch assignment under those memberships. Membership, assignment, and audit history remain preserved as state-transition records. Notify each affected shop's remaining owner and authorized managers; do not send a redundant notification to the account being deleted. Deleted-account personal-data references follow the applicable account-deletion and retention policy. The same workflow cancels all pending shop invitations, join requests, manager invitations, and barber-to-branch assignment requests where the deleted account is requester, invitee, or intended assignee; preserve cancellation/audit history and notify the other affected participants. Do not auto-accept or transfer pending items; completed/finalised items remain unchanged. Retained shop history remains visible to that shop's owner and authorized managers, with the deleted person's identity replaced by the neutral label “Deleted account”.
- **Administrative-area resolution:** reuse the configured self-hosted Nominatim/OSM source worldwide. The current Algeria-only development extract is a resource-constrained local choice, not a product boundary; re-import a suitable extract if the current one lacks the required objects or boundary geometry. Keep identifiers, administrative levels, and display naming country-neutral while respecting local hierarchies. Only investigate a separate geographic source if Nominatim/OSM cannot provide the required coverage or geometry.
- **Completion checklist and weights:** agree the exact V1 fields and category weights after the V1 profile-field inventory. The percentage is guidance, not a publication/discovery/booking gate.
- **Map renderer and tiles:** confirmed architecture — use MapLibre GL JS in the Vue/Tauri WebView with vector tiles. Stadia Maps is the initial hosted provider integration target, but provider URL/style/credentials stay configurable and replaceable. Stadia's documented OpenMapTiles source has native zoom 0–14; the branch-picker camera may provisionally zoom to 18 by overzooming source z14, subject to Android/iOS usability tests. Use MapLibre's default dynamic tile cache initially and honor provider HTTP cache headers in the local device cache. Do not prefetch tiles, create a backend proxy/server cache, or start offline downloads in B2. Keep OSM/provider attribution visible, keep keys out of source control and Vite variables, and monitor Stadia credit usage with the dashboard's 80% warning. See the Map rendering section in [External Integrations](../../architecture/external-integrations.md).
- **Branch monetization:** architecture readiness is confirmed (no fixed database branch cap; later server-side plan entitlements; preserve branch records on downgrade and block new creation when over allowance). Actual free/paid allowances, pricing, and the operational treatment of existing branches after downgrade are deferred to the later monetization phase.
- **Shop publication and owner visibility:** confirmed — a shop starts as a private draft and is published/discoverable only after public identity + first confirmed branch + at least one eligible barber assigned to that branch. An eligible barber has an active shop membership, an explicitly approved and active branch assignment, and a listed public barber profile; pending/rejected assignment requests do not count. If a published shop later loses its last eligible barber, retain the shop and all its data but automatically hide it from public discovery until an eligible barber is assigned again; discovery is then restored automatically unless the owner has paused visibility. The owner alone can pause/reactivate public visibility. Effective discovery requires both owner-enabled visibility and current eligibility. Reactivation does not bypass the eligibility conditions. Pausing never deletes or archives shop data. The owner may also close the shop: this immediately hides it, disables new membership requests/invitations and new barber-to-branch assignments, and preserves all existing records. The owner may reopen it later, but visibility/discoverability still requires owner-enabled visibility and current eligibility. Branch locations must also have an owner/authorized-manager-confirmed map pin before being persisted; GPS and reverse-geocoded address suggestions are not confirmation.
- **Profile image:** decide whether V1 reuses the saved client avatar, offers a separate barber-profile image upload, or supports both. Do not silently assume an image is mandatory.

The following are now confirmed and should not be reopened as unresolved questions: multiple shop memberships per barber; shop work and home visits may be combined; mobile coverage is selected by towns/communes; a mobile-only barber does not need a shop.

## 10. Acceptance boundaries

The initial Become a Barber mission is complete when an existing client can create one owned public barber profile, configure one or more authorized shop memberships and branch assignments, configure mobile service coverage, or configure both; confirm exact shop-branch locations where applicable; publish immediately; retain the client capability; and explicitly switch workspace without account duplication.

It does not include service menus, pricing, durations, booking, schedules, payment, reviews, staff management, legal verification, or self-claiming older unowned directory records.
