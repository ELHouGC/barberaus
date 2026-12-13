# Barber discovery — V1

## Product behavior

The client's location is an input to a discovery request, not a profile preference.

- Entering the discovery screen starts with no selected area and an empty barber list.
- The client must explicitly confirm a geocoded place or confirm the reverse-geocoded GPS suggestion.
- A confirmed point is kept only in the active discovery view and sent with the selected radius.
- The client position and selected radius are not written to the client profile, event stream, or a persistent client-location table.
- A free-text manual area is not a coordinate. It may be shown as the selected label, but it cannot trigger a radius search.
- Changing the area clears the previous barber results immediately.
- Changing the radius issues a new search from the same currently confirmed point.
- The API returns listed profiles with at least one assigned location in range, ordered by distance. One nearest in-range location is shown for each profile.

The client does not receive placeholder/demo barber cards. A new or unpopulated deployment legitimately returns an empty list until genuine profiles and branch positions are provisioned.

## Search API

POST /api/v1/me/barbers/search (authenticated)

Request:

~~~json
{
  "latitude": 36.75,
  "longitude": 3.05,
  "radius_km": 5
}
~~~

- Latitude and longitude must be finite WGS84 decimal degrees and within their valid ranges.
- Radius is restricted to the UI choices: 3, 5, 10, or 25 kilometres.
- Client coordinates are not persisted by this endpoint.

Success data is an array containing:

| Field | Meaning |
|---|---|
| barber_id | Stable public directory profile identifier |
| display_name | Public barber name |
| business_name | Optional shop/business label |
| profile_image_url, profile_image_alt | Optional public image and description |
| specialties | Verified service/specialty labels only |
| location_name, location_address | Optional nearest matching branch labels |
| distance_km | Database-computed distance from the requested point |

The query uses PostGIS GEOGRAPHY(POINT, 4326), ST_DWithin in metres, and the existing GiST index on locations.location. A lateral nearest-branch lookup prevents one barber with multiple branches from appearing multiple times. Results are capped at 100.

## Profile data boundaries

The initial directory is manually provisioned. barber_profiles is the public directory identity and may exist without a Barberaus login account. user_id is optional and unique, reserved for a future verified account claim. barber_location_assignments associates one profile with one or more rows in the existing locations table.

Only publish real, verified facts. Do not populate or display ratings, reviews, prices, schedules, or availability until those facts have an agreed source and data model. Missing images and specialties remain absent rather than being fabricated. The current client supports radius search and local filtering on returned specialties.

Follow/unfollow controls are not shown in this discovery slice: the existing follow command is not yet connected to canonical directory profile identities, and no durable unfollow operation exists.

## Out of scope

- Barber self-onboarding or profile editing.
- Client-location persistence or location restore.
- Booking, payments, reviews, ratings, schedules, availability, and map-based route guidance.
- Search-provider changes: Nominatim remains the existing location-selection provider. Photon is not part of this milestone.
