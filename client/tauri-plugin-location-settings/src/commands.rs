use tauri::{AppHandle, command, Runtime};

#[cfg(mobile)]
use crate::LocationSettingsExt;

#[command]
pub(crate) async fn open_location_settings<R: Runtime>(
    app: AppHandle<R>,
) -> std::result::Result<(), String> {
    #[cfg(mobile)]
    {
        app.location_settings()
            .open_location_settings()
            .map_err(|error| error.to_string())
    }

    #[cfg(desktop)]
    {
        let _ = app;
        Err("Opening device settings is only supported on mobile.".to_string())
    }
}

#[command]
pub(crate) async fn request_location_permission<R: Runtime>(
    app: AppHandle<R>,
) -> std::result::Result<String, String> {
    #[cfg(mobile)]
    {
        app.location_settings()
            .request_location_permission()
            .map_err(|error| error.to_string())
    }

    #[cfg(desktop)]
    {
        let _ = app;
        Err("Location permissions are only available on mobile.".to_string())
    }
}

#[command]
pub(crate) async fn is_location_services_enabled<R: Runtime>(
    app: AppHandle<R>,
) -> std::result::Result<bool, String> {
    #[cfg(mobile)]
    {
        app.location_settings()
            .is_location_services_enabled()
            .map_err(|error| error.to_string())
    }

    #[cfg(desktop)]
    {
        let _ = app;
        Err("Location Services are only available on mobile.".to_string())
    }
}