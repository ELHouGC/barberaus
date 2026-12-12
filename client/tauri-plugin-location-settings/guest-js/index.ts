import { invoke } from '@tauri-apps/api/core'

export async function openLocationSettings(): Promise<void> {
  await invoke<void>('plugin:location-settings|open_location_settings')
}

/**
 * Ask the operating system for location authorization without requiring
 * device-wide Location Services to be enabled first.
 */
export type LocationPermissionResult = 'granted' | 'denied' | 'services-disabled'

export async function requestLocationPermission(): Promise<LocationPermissionResult> {
  return await invoke<LocationPermissionResult>(
    'plugin:location-settings|request_location_permission',
  )
}

/**
 * Read the device-wide Location Services switch independently of app permission.
 */
export async function isLocationServicesEnabled(): Promise<boolean> {
  return await invoke<boolean>(
    'plugin:location-settings|is_location_services_enabled',
  )
}
