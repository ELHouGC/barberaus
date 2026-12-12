# Tauri Plugin: Location Settings

A Tauri v2 plugin for requesting location authorization independently of the system-wide Location Services switch, checking that switch, and opening app settings.

## Supported Platforms

- Android: Opens device-wide Location Services settings.
- iOS: Requests When-In-Use authorization without checking the system-wide switch, reports whether system Location Services are enabled, and opens the application's settings page. iOS does not expose a supported public URL for opening the global Location Services screen directly; users may need to navigate to Settings → Privacy & Security → Location Services.

## Usage

```typescript
import { openLocationSettings } from "tauri-plugin-location-settings-api";

await openLocationSettings();
