# Tauri Plugin location-settings

A Tauri v2 plugin that requests app location authorization independently of device-wide Location Services, checks the device-wide switch, and opens platform-specific settings.

## Supported Platforms

| Platform | Behavior |
|---|---|
| Android | Opens device-wide Location Services settings |
| iOS | Requests When-In-Use authorization; checks system Location Services; opens the application's settings page (the user must navigate to Privacy & Security → Location Services to change the global switch) |
| Desktop | Not supported |

## Installation

Add the Rust plugin as a local dependency in your Tauri application.

Register the plugin:

```rust
.plugin(tauri_plugin_location_settings::init())


Grant the frontend capability:
"location-settings:default"

Frontend Usage
import { openLocationSettings } from "tauri-plugin-location-settings-api";
await openLocationSettings();