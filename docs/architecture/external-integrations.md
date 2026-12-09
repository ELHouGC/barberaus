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

## Nominatim

The Compose setup includes Nominatim and an Algeria OpenStreetMap import. The current application API does not call it; location coordinates/city are not currently persisted or used for server-side discovery. Do not present Nominatim as an integrated discovery capability.

## Tauri native capabilities

The client currently includes:
- Camera plugin.
- Dialog/filesystem-based gallery selection.
- HTTP plugin for native API transport.
- Geolocation plugin.
- Local location-settings plugin for native settings navigation.

The current client validator accepts JPEG, PNG, and WebP up to 5 MB as a client-side usability check. Server/provider validation remains authoritative.

## Platform verification

Android and iOS plugin behavior, permissions, app lifecycle, and networking must be tested independently. Source configuration does not prove native compatibility.

## Not integrated

Stripe and subscription/payment flows are not part of the current Barberaus implementation or V1 scope.
