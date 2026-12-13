# Barber discovery — V1

## Product behavior

The client's location is an input to a discovery request, not a profile preference.

- Entering discovery starts with no selected area and an empty barber list.
- The client explicitly confirms a geocoded place or confirms the reverse-geocoded GPS suggestion.
- A confirmed point is held only in the active discovery view and sent with the selected radius.
- The client position and selected radius are never written to the client profile, event stream, or a persistent client-location table.
- Free-text manual area is a label only; it cannot trigger a radius search.
- Changing area clears prior results. Changing radius reissues a search from the same confirmed point.
- Search returns each listed barber once, with the nearest branch inside the selected radius.

No demo barber records are returned. A clean deployment legitimately returns an empty list until verified profiles and branch locations are provisioned.

## Identity and profile data

`barber_profiles` is the normalized write-side source for public barber profiles. A profile has a stable `barber_id` and may exist before its owner has a Barberaus login account. The optional `user_id` is reserved for future account claiming; no fake `user_credentials` row is created.

A database projection trigger maintains the `barber_profile` section for that same stable ID in the existing `user_views` unified read model. Discovery reads public profile attributes from `user_views`; branch coordinates continue to come from the existing PostGIS `locations` and `barber_location_assignments` tables. Discovery, location assignment, profile details and follow operations all use the same `barber_id`.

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

The response contains `barber_id`, `display_name`, optional business/image fields, verified specialties, computed `follower_count`, nullable `rating` and `available`, nearest branch labels, and PostGIS-computed `distance_km`.

The query uses PostGIS GEOGRAPHY(POINT, 4326), `ST_DWithin` in metres, and the existing GiST index. A lateral nearest-branch lookup prevents one barber with multiple branches from appearing more than once. Results are capped at 100.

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
