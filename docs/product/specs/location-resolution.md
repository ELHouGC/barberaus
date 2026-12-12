# Specification — Client Location Resolution

**Status:** A4.1 implementation contract. Confirmed-location persistence is a separate A4.2 task.

## User outcome

After the client explicitly requests device location, Barberaus resolves the coordinates through its configured, self-hosted Nominatim service. The application presents a human-readable area and requires the user to confirm it before using it as the current onboarding search area.

## Request and response

Authenticated endpoint:

`POST /api/v1/me/location/reverse`

Request body:

```json
{
  "latitude": 36.75,
  "longitude": 3.05
}
```

The backend validates finite WGS84 coordinates: latitude is between -90 and 90; longitude is between -180 and 180.

Successful response data contains:
- `display_name`: Nominatim's human-readable result.
- `locality`: first available value in city, town, village, municipality, suburb, hamlet order.
- `district`: first available value in city_district, district, county order.
- `region`: state or region.
- `country` and `country_code`.

A missing result is returned as `LOCATION_NOT_FOUND`. Missing configuration, timeout, or upstream failure is returned as `SERVICE_UNAVAILABLE`; raw upstream details are not exposed to the client.

## Runtime configuration

Set `NOMINATIM_BASE_URL` in the Rust API environment. For the API running on the host while Nominatim runs in the Compose container, use `http://127.0.0.1:8081`. For an API running inside the same Compose network, use `http://nominatim:8080`.

The application must not call the public Nominatim service directly. Coordinates are sent to the configured local Nominatim service from the authenticated POST request. The Rust API does not write them to its own application logs or database; because Nominatim receives latitude/longitude as query parameters, its HTTP access logs may contain them and must follow the same access and retention controls as other location data.

## Confirmation and boundaries

- GPS coordinates are requested only after the user taps the location action.
- A reverse-geocoded result is only a suggestion until the user taps **Use this area**.
- On confirmation, the current onboarding store receives the selected display locality and coordinates.
- Manual city entry remains text-only and clears coordinates; it is not silently geocoded.
- The current city, coordinates, and radius remain transient Pinia state in A4.1. Durable profile storage and restoration belong to A4.2.
- Barber suggestions still use the existing demo data in this slice. Real barber suggestions and persisted follow state are later A4 work.
- The UI displays OpenStreetMap contributor attribution when showing the resolved result.
