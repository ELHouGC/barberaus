const COMMANDS: &[&str] = &[
    "open_location_settings",
    "request_location_permission",
    "is_location_services_enabled",
];

fn main() {
    tauri_plugin::Builder::new(COMMANDS)
        .android_path("android")
        .ios_path("ios")
        .build();
}