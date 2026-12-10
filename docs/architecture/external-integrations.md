# External Integrations and Native Capabilities

## Cloudinary

Current avatar flow:
1. Authenticated client requests upload signature metadata from the API.
2. Server creates a scoped signature for the user's folder.
3. Client uploads image bytes directly to Cloudinary.
4. Client submits the image URL and crop metadata to the API.
5. Server validates that the URL belongs to the configured Cloudinary host/cloud and the current user's folder before recording the avatar update.

Do not expose Cloudinary API secrets to the client.

## Email — Resend

The server uses a console sender in development and Resend in production for email verification. Production sender configuration and domain readiness are deployment concerns.

## Nominatim — self-hosted local service

### Existing infrastructure

The repository already defines a local Nominatim service in server/docker-compose.yml:

| Setting | Current Compose configuration |
|---|---|
| Image | mediagis/nominatim:5.3 |
| Container API port | 8080 |
| Host binding | 127.0.0.1:8081:8080 |
| Health check | GET http://localhost:8080/status inside the container |
| Persistent data | Named volume nominatim_data mounted at /var/lib/postgresql/16/main |
| Runtime env file | server/src/infrastructure/nominatim/.env |
| Example dataset | Algeria Geofabrik PBF |
| Example import style | address |
| Example import threads | 2 |
| Example update mode | none |

The committed .env.example documents the expected runtime environment. It uses an Algeria PBF URL, address import style, two threads and disabled replication updates by default. The actual runtime .env is not committed and must remain secret/local configuration.

When the Barberaus API runs directly on the host, its Nominatim base URL will normally be http://127.0.0.1:8081. If the API later runs as a service on the same Compose network, use http://nominatim:8080. Make the base URL configurable; do not bake either topology into code. The current Compose file does not include the Barberaus API service itself.

This repository configuration establishes the intended local service. Container health and actual imported-data coverage must still be verified in the target development environment before calling the integration complete.

### Planned application integration

- The mobile client gets coordinates only after an explicit user action using the native geolocation plugin.
- The client sends coordinates to Barberaus; the backend calls the self-hosted Nominatim instance. The mobile client must not call the provider directly.
- Use the reverse endpoint and request a structured output such as format=geocodejson.
- Map the response into a small Barberaus DTO (locality/city, district/suburb where available, state/wilaya, country, country code and display label). Do not expose the raw provider response as the product contract.
- Present the locality as a candidate and let the user confirm or correct it. A reverse lookup returns the nearest suitable indexed object; it is not guaranteed to be the exact address of the supplied coordinate.
- Persist only the confirmed client search location and the agreed location precision through the client-profile domain.
- Add timeouts, input/range validation, bounded retries, sensible caching and observability without logging precise coordinates.
- Display OpenStreetMap attribution where the data is shown.
- Keep the provider boundary configurable so the app is not tied to a particular service deployment.

This onboarding work is reverse geocoding, not autocomplete or a general-purpose geocoding product. Manual city input remains a user fallback; do not silently convert free text into coordinates.

### References

- [Nominatim reverse API documentation](https://nominatim.org/release-docs/latest/api/Reverse/)
- [Nominatim administration and replication](https://nominatim.org/release-docs/latest/admin/Replication/)

## Tauri native capabilities

The client currently includes:
- Camera plugin.
- Dialog/filesystem-based gallery selection.
- HTTP plugin for native API transport.
- Geolocation plugin.
- Local location-settings plugin for native settings navigation.

The current client validator accepts JPEG, PNG and WebP up to 5 MB as a client-side usability check. Server/provider validation remains authoritative.

## Platform verification

Android and iOS plugin behavior, permissions, app lifecycle, and networking must be tested independently. Source configuration does not prove native compatibility.

## Not integrated

Stripe and subscription/payment flows are not part of the current Barberaus implementation or V1 scope.
