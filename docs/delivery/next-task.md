# Delivery Handoff — B2 Work Arrangements

**Snapshot date:** 2026-12-18  
**Repository:** `ELHouGC/barberaus`  
**Current implementation branch:** `feat/barber-profile-creation`  
**Capability/workspace PR:** [#22](https://github.com/ELHouGC/barberaus/pull/22), draft  
**Initial barber onboarding PR:** [#23](https://github.com/ELHouGC/barberaus/pull/23), draft, stacked on #22  
**Documentation PR:** [#24](https://github.com/ELHouGC/barberaus/pull/24), draft, stacked on #23

## Current implementation and verification

- PRs #17–#21 are merged. PR #21 split account/client views from normalized barber profiles.
- PR #22 implements canonical barber ownership, typed `active_workspace`, protected workspace switching, and client auth changes.
- PR #23 implements initial owned barber-profile creation, specialty catalogue, Vue onboarding, minimal Barber workspace, and workspace return.
- The user reports **100 Rust tests passing** and has run Android E2E against the initial onboarding integration.
- Android E2E exposed two client-side issues: the client avatar did not show after returning to Client, and the capability card showed a stale “Become a Barber” action.
- Three targeted fixes have been pushed to PR #23:
  - [Use current barber capability in the client home card](https://github.com/ELHouGC/barberaus/commit/6762a97c4ed83ecf42f4ace3e23d062b72ef42d8)
  - [Refresh the client projection on workspace return](https://github.com/ELHouGC/barberaus/commit/eb0293b7becb808003062af4a1fe6736b387f9fb)
  - [Refresh the client projection after onboarding](https://github.com/ELHouGC/barberaus/commit/cab63b70ed7733a2c52d97852147675ee5586d5b)
- Those latest UI fixes still need the user's focused Android retest. Do not claim they are verified until the user reports the result.
- No implementation PR has been merged without explicit approval.

## Agreed roadmap — preserve this order

| Milestone | Scope |
|---|---|
| **B2** | Shops, memberships, branches, mobile coverage |
| **B3** | Service catalogue and barber-owned service management |
| **B4** | Availability and schedules |
| **B5** | Booking workflow |
| **Later** | Payments, cancellations, reviews and business analytics |

Community sharing is also deferred for later. See [Community and Sharing](../product/specs/community-sharing.md).

**Do not start B5 booking now. The next milestone is B2.**

## Next task — B2 source and domain audit

Before changing code or schema, inspect the actual implementation and map the existing relationships:

1. Read the migrations defining `barber_profiles`, `locations`, and `barber_location_assignments`.
2. Trace every backend query/command/API that reads or writes barber locations and discovery results.
3. Inspect `AuthContext`, `barber_profiles.user_id`, and the current authorization patterns to ground shop membership permissions.
4. Reuse the documented self-hosted Nominatim/OSM integration for a worldwide product. Inspect the existing adapter and current development extract for the OSM object identifiers and boundary geometry needed by mobile coverage. The Algeria-only extract is a local resource-capacity choice; if it lacks the needed objects, re-import a suitable larger or different extract rather than constraining the product or adding another geocoder by default.
5. Record the exact current schema and constraints, then propose the smallest normalized B2 model.

**Phase 0 constraints confirmed by the product owner:**

- The current development database is disposable. B2 does not need to backfill or preserve its existing development rows. Design the new schema, reset the local database, and verify the complete migration sequence from an empty database. This is not authorization to discard future shared or production data.
- Keep the existing self-hosted Nominatim service and Barberaus integration as the geographic platform. Design mobile coverage for worldwide use, not only Algeria. The current Algeria-only import is due to development storage/compute limits, not a product limitation; if it lacks required town/commune OSM objects or polygons, re-import a larger or different extract suitable for the development task. Extend the existing adapter/DTO as needed. Production deployment must provision and update Nominatim data for the intended worldwide coverage.
- Use MapLibre GL JS in the Vue/Tauri WebView with vector tiles; Stadia Maps is the initial hosted integration target, but the provider/style URL and credentials remain configurable. Use Stadia source zoom 0–14 with a provisional branch-picker camera maximum of 18 via overzoom, and preserve provider source `maxzoom` from TileJSON/style metadata. Start with MapLibre's default dynamic cache, honor permitted local HTTP cache headers, avoid prefetch and duplicate map instances, and do not implement server-side caching/proxying or offline tile packs. Keep attribution, protect/rotate credentials, enable credit alerts, and verify WebGL2 on actual Android/iOS WebViews. The detailed contract is in [External Integrations](../architecture/external-integrations.md).
- Support-approved branch hard deletion and Support-assisted resolution of closed-shop ownership before account deletion require a Backoffice management system. Defer that Backoffice and both support workflows beyond B2. In B2, branch hard deletion is unavailable (reversible owner-controlled deactivation remains supported), and account deletion stays blocked while the account owns a closed shop until the future support process exists.

The B2 design must support:

- A barber belonging to multiple shops.
- Multiple branches per shop, each with one canonical PostGIS location.
- Explicit assignments for the particular branches where each barber works.
- Membership authorization and shop roles/lifecycle.
- Mobile/home-visit coverage by stable commune/town IDs, alongside or independently of shop work.
- A mobile-only barber with no shop affiliation.
- Customer destination addresses remaining separate from public work arrangements.

### B2 source audit — current implementation facts

The initial source inspection confirms these boundaries:

- `barber_profiles` is the canonical public profile, keyed by `barber_id`; nullable unique `user_id` represents ownership. `business_name` is only an optional string, not a shop.
- `locations` stores a PostGIS `GEOGRAPHY(POINT, 4326)` and has a GiST spatial index. Its current `name` and `address` fields are nullable.
- `barber_location_assignments` currently relates `barber_id` directly to `location_id`, has `is_primary`, a composite primary key, and a partial unique index allowing one primary location per barber. Its current FK targets `barber_profiles(barber_id)`.
- `PgBarberDiscoveryRepository` searches through that direct assignment, uses `ST_DWithin` and `ST_Distance`, and returns the nearest matching physical location per published barber. A B2 migration must account for this read path and preserve intended discovery behavior.
- The inspected migration set contains no first-class shop, shop membership, shop branch, barber-to-branch assignment, or administrative-area/mobile-coverage table.
- Nominatim is already integrated as the self-hosted reverse/text place resolver. The current development instance uses an Algeria-only OpenStreetMap extract because of local storage/compute capacity; this is not a product or schema restriction. The existing application DTO maps locality/district/region labels and coordinates but does not expose OSM object references or administrative boundary geometry. Nominatim supports OSM object references and optional polygon output; Phase 0 must verify suitable town/commune (or locally equivalent) objects in the current extract. If they are missing, re-import a suitable extract. Keep the coverage model country-neutral and account for country-specific administrative hierarchies; a separate geographic source is not the default plan.
- `AuthContext` exposes the authenticated `user_id` and `active_workspace`. `require_auth` validates the token and blacklist, but does not itself authorize shop membership or require the BARBER workspace. Existing owned-profile operations derive ownership from `AuthContext`; B2 needs explicit resource-level authorization.
- Generic access error variants exist, but no shop/tenant/role policy or reusable membership authorization implementation is present in the inspected source.

### B2 design implications

1. A branch should own/reference one canonical PostGIS location; several barbers working at the same branch should share that branch/location rather than duplicate physical points.
2. Barber-to-branch assignment must be constrained by an active membership in the branch's owning shop and an explicit approval by the owner or an authorized manager.
3. Shop membership authorization needs a lifecycle and permissions model; it cannot be inferred from the current `active_workspace` alone.
4. Mobile coverage should use the existing Nominatim/OSM source to resolve selectable towns/communes or their local equivalents worldwide. A centroid or display label alone is insufficient for area containment; verify usable OSM references and boundary geometry, re-import a suitable development extract if needed, and store/query canonical coverage geometry in the application PostGIS database where appropriate. Do not assume every country uses the same administrative hierarchy or terminology.
5. Use OpenStreetMap-derived tiles for the interactive branch-pin picker. Keep the tile endpoint configurable, preserve visible attribution, and choose a provider/deployment whose production terms and capacity are appropriate.
6. The current discovery query must be revised to include shop-branch paths and the separately defined mobile-coverage path, while avoiding duplicate barber results.

This source audit is not an approved schema. The product-level decisions below have been confirmed. Exact table names, constraints, lifecycle implementation, and Nominatim area-resolution contract still require technical design. Existing development rows do not require a backfill because the current database is disposable.

## B2 product decisions confirmed

- A shop is a shared business identity independent of a barber profile. The architecture can support a non-barber business owner; initial shop creation is exposed to accounts with an owned barber profile.
- A shop has exactly one owner. Only the owner can appoint a manager by inviting an existing active shop member; the invitee must accept before manager permissions activate. Only the owner can revoke manager permissions immediately; revocation preserves the underlying shop membership and any barber branch assignments. Managers cannot appoint/revoke other managers or transfer ownership. Management authority remains separate from barber-to-branch assignments.
- A barber with active shop membership may request assignment to an active branch. Every request requires explicit approval/rejection by the owner or an authorized manager; pending/rejected requests do not make the barber discoverable. The barber may withdraw a pending request but cannot self-approve.
- The owner or an authorized manager can remove an active barber-to-branch assignment immediately, without a notice/grace period. This does not end shop membership or remove assignments at other branches. The removal is auditable, and branch discoverability is recalculated immediately.
- The owner or an authorized manager can immediately terminate a barber member's entire membership in that shop. The same workflow applies regardless of whether the owner or a manager performs the removal. All of the barber's assignments in that shop are deactivated; other shop memberships, profile, and mobile coverage are unaffected. Managers cannot remove the owner or another manager; ownership changes only through accepted transfer. Membership termination is retained as an auditable state transition; the affected barber and shop owner/authorized managers (excluding the actor from redundant notifications) are notified.
- A barber whose shop membership was terminated may rejoin only through the normal membership workflow (barber request plus owner/manager approval, or shop invitation plus barber acceptance). Rejoining creates a new membership record; the previous membership and assignment history remain preserved and are not reactivated or overwritten.
- A barber may voluntarily leave a shop at any time; the sole owner must transfer ownership first. Voluntary departure immediately terminates that membership and deactivates its branch assignments, preserves history, and sends a confirmation notification to the departing barber plus notifications to the owner/managers. The confirmation identifies the shop and confirms membership/assignment termination. Other shop memberships, barber profile, and mobile coverage remain unaffected.
- Reservation/client notifications are independent from shop-membership notifications. At B5, any reservations affected by a barber's departure or branch-assignment loss must follow the reservation lifecycle and notify their clients separately. Leaving a shop must not silently cancel or mutate reservations; B2 does not implement this booking behavior.
- Both join paths exist: barber join requests require owner/manager approval; shop invitations require barber acceptance.
- Ownership transfer is a two-party proposal to an existing active member. The proposed owner must accept; the previous owner becomes a manager or barber member selected in the proposal. The change is atomic.
- Shop name is required but not globally unique. Initial profile description, logo, cover image, and contact information are optional.
- Every branch has a stable ID, a required display name unique within its shop, and one confirmed physical PostGIS location. Owner/manager must explicitly confirm the adjusted map pin; GPS and reverse-geocoding are suggestions only.
- A branch is publicly discoverable only while it has an eligible barber: active shop membership, explicitly approved and active branch assignment, and listed public barber profile. Pending/rejected assignment requests do not count. An unstaffed branch remains stored but hidden.
- A shop starts private and becomes discoverable with a confirmed first branch and at least one eligible barber. Shop-level owner pause and closure override branch eligibility; an eligible barber's return restores discovery automatically unless visibility is paused or the shop is closed.
- Shop closure preserves records and disables new join requests/invitations and branch assignments. Reopening does not bypass visibility or eligibility requirements.
- Multi-branch support is included structurally, with no fixed database branch cap. Future paid-plan limits are server-side entitlements; downgrade must not delete branches. Pricing and exact limits are deferred.
- Branch hard deletion is unavailable to shop owners/managers. Only an explicitly accepted deletion request from authorized Barberaus Support may authorize deletion, even where history exists. The workflow must preserve an audit trail and handle historical references under the applicable retention policy; this product rule is not itself a legal-compliance guarantee.
- Ordinary branch deactivation is reversible and does not require Support: the shop owner can deactivate a branch, which hides it from discovery and prevents new barber assignments while preserving all existing records and assignments. Reactivation restores it only when normal shop/branch eligibility rules are met.
- An account cannot be deleted while it owns a shop. For an active shop, the owner must first complete an accepted ownership transfer. A closed shop requires a controlled Support-assisted ownership-transfer or closure/retention resolution before account deletion, so the business is not orphaned; the exact Support workflow and retained-record handling remain to be defined.
- Account deletion for a non-owner account terminates all active memberships in shops where the account is a manager or ordinary barber member, and deactivates all branch assignments under those memberships. Preserve membership, assignment, and audit history; notify each affected shop's remaining owner and authorized managers, excluding the deleted account from redundant notifications. Apply the account-deletion/retention policy to personal-data references.
- The same account-deletion workflow cancels every pending shop invitation, join request, manager invitation, and barber-to-branch assignment request where the deleted account is the requester, invitee, or intended assignee. Do not auto-accept or transfer pending items. Preserve cancellation/audit history and notify the other affected participants. Completed or otherwise finalised items remain unchanged.
- Retained shop membership, branch-assignment, and audit history remains visible to that shop's owner and authorized managers. Replace the deleted account's personal identity with the neutral label “Deleted account” wherever it appears in those shop-history views.

## B2 decisions still to resolve

- Finalize the country-neutral mobile-coverage identity and geometry contract using Nominatim/OSM object references and canonical application PostGIS geometry. Verify the current development extract or re-import a suitable one if needed; production Nominatim data and capacity must support the intended worldwide service footprint.
- Determine the schema-level replacement/retirement of `barber_location_assignments` as it becomes shop-owned branch assignments. Existing development rows and manually provisioned development records do not need a data backfill because the database is disposable.
- How discovery combines shop-branch and mobile-coverage paths without duplicating barber results.
- **Deferred beyond B2:** Support-approved branch hard deletion and Support-assisted resolution of closed-shop ownership before account deletion. Both require the future Backoffice management system. Until it exists, branch hard deletion is unavailable and account deletion remains blocked while the account owns a closed shop.
- Verify the Nominatim/OSM object identity and polygon geometry available for the needed administrative areas in the current development extract; re-import a suitable extract if necessary. Confirm the intended production Nominatim data/deployment and update strategy can support worldwide coverage.
- Select the production OSM-derived tile provider/deployment and verify its terms, attribution, caching, and capacity.

Keep this milestone limited to B2. Do not design B3 services, B4 schedules, or B5 booking as part of this task.

## Explicit exclusions from B2

- Service catalogue or barber-owned service CRUD (B3).
- Working schedules, exceptions, and availability slots (B4).
- Booking/reservation endpoints, confirmation state machines, and booking UX (B5).
- Payments, cancellations, reviews, business analytics, and community feed/sharing (Later).

## Working rules

- Inspect source, migrations, routes, and tests before modifying them.
- Keep confirmed requirements distinct from proposals and unresolved choices.
- Reuse PostGIS `locations`; do not add a duplicate geospatial system.
- Keep `account_views` limited to account/client projection data.
- Report implementation and verification separately.
- No GitHub Actions workflows/minute consumption unless requested.
- No PR merge without explicit product-owner approval.
