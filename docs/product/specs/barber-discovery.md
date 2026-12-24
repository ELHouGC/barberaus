# Barber discovery — V1

## Product behavior

The client's location is an input to a discovery request, not a profile preference.

- Entering discovery starts with no selected area and an empty barber list.
- The client explicitly confirms a geocoded place or confirms the reverse-geocoded GPS suggestion.
- A confirmed point is held only in the active discovery view and sent with the selected radius.
- The client position and selected radius are never written to the client profile, event stream, or a persistent client-location table.
- Free-text manual area is a label only; it cannot trigger a radius search.
- Changing area clears prior results. Changing radius reissues a search from the same confirmed point.
- Search returns each eligible listed barber once. A shop arrangement qualifies through a published, publicly visible shop, an active branch, the barber's active shop membership and an active assignment to that branch; the branch must be inside the selected radius. A mobile arrangement qualifies when the confirmed search point is covered by one of the barber's selected administrative service-area polygons. The selected radius does not apply to mobile eligibility. A barber qualifying through both paths still appears once with both work arrangements.

No demo barber records are returned. A clean deployment legitimately returns an empty list until verified profiles and branch locations are provisioned.

## Identity and profile data

`barber_profiles` is the normalized write-side source for public barber profiles. A profile has a stable `barber_id` and may exist before its owner has a Barberaus login account. The optional `user_id` is reserved for future account claiming; no fake `user_credentials` row is created.

A database projection trigger maintains the `barber_profile` section for that same stable ID in the existing `user_views` unified read model. Discovery reads public profile attributes from `barber_profiles`; follower counts come from client-profile follow projections. Shop branch coordinates come from normalized `shops`, `shop_branches` and PostGIS `locations`; mobile eligibility comes from `barber_mobile_service_areas` and `geographic_areas`. The legacy `barber_location_assignments` relation is not used by the unified discovery query. Discovery, profile details and follow operations all use the same `barber_id`.

The profile section carries display name, listing state, business name, image metadata, specialties, follower count, rating and availability. The discovery query derives the current follower count from client-profile followed-ID projections. Rating and availability are nullable until verified values and their update workflows exist. Missing data is shown as unavailable, never invented.

## Search API

`POST /api/v1/me/barbers/search` (authenticated)

Request:

~~~json
{
  "latitude": 36.75,
  "longitude": 3.05,
  "radius_km": 5
}
~~~

Latitude/longitude must be finite WGS84 decimal degrees within range. Radius is restricted to 3, 5, 10, or 25 kilometres. The request point is not persisted.

The response contains `barber_id`, `display_name`, optional business/image fields, verified specialties, computed `follower_count`, nullable `rating` and `available`, optional nearest physical-branch labels, nullable `distance_km`, and `work_arrangements`. Each arrangement is either `shop_branch` (shop and branch identity, physical location and branch distance) or `mobile_service_area` (area identity, name and country code). `distance_km` is the nearest qualifying physical branch distance and is `null` for mobile-only results; no mobile travel distance is inferred.

The shop path uses PostGIS GEOGRAPHY(POINT, 4326), `ST_DWithin` in metres, and the existing location GiST index. The mobile path uses `ST_Covers` against the selected WGS84 MultiPolygon boundaries and the geographic-area GiST index. Eligible arrangements are unioned, the 100-result cap is applied to distinct barber identities, and the response includes every matching arrangement for each selected barber.

## Follow and unfollow

Both actions use the existing client-profile aggregate and event stream.

| Method | Path | Behavior |
|---|---|---|
| POST | `/api/v1/me/barbers/{barber_id}/follow` | Follows a validated initialized barber profile; rejects self-follow and duplicate follow. |
| DELETE | `/api/v1/me/barbers/{barber_id}/follow` | Removes the follow. Repeating the request when already unfollowed is an idempotent no-op. |
| GET | `/api/v1/me/profile` | Returns `followed_barber_ids` from the unified client-profile projection for reload restoration. |

`BarberFollowed` and `BarberUnfollowed` events update the client aggregate and its `user_views` projection. The client card and profile sheet use these APIs; local Pinia state is updated only after a successful response.

## Out of scope

- Barber self-onboarding, account claiming and profile editing.
- Booking, payments, review submission, rating aggregation and schedule management.
- Persistent client-location storage or location restore.
- Search-provider changes: Nominatim remains the location-selection provider; Photon is not part of this milestone.
