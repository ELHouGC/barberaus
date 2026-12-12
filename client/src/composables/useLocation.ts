import {
  getCurrentPosition,
} from '@tauri-apps/plugin-geolocation'
import {
  isLocationServicesEnabled,
  requestLocationPermission,
} from 'tauri-plugin-location-settings-api'

export type CurrentLocationResult =
  | {
      status: 'success'
      latitude: number
      longitude: number
      accuracyMeters: number
      timestamp: number
    }
  | {
      status: 'permission-denied'
    }
  | {
      status: 'services-disabled'
    }
  | {
      status: 'unavailable'
    }

export async function getCurrentDeviceLocation(): Promise<CurrentLocationResult> {
  try {
    // Permission comes first. Unlike Tauri geolocation's checkPermissions /
    // requestPermissions commands, this native bridge does not reject when
    // the system-wide Location Services switch is off.
    const permissionGranted = await requestLocationPermission()

    if (!permissionGranted) {
      return { status: 'permission-denied' }
    }

    // Only after app authorization do we inspect the separate device switch.
    const servicesEnabled = await isLocationServicesEnabled()

    if (!servicesEnabled) {
      return { status: 'services-disabled' }
    }

    const position = await getCurrentPosition({
      enableHighAccuracy: true,
      timeout: 15_000,
      maximumAge: 60_000,
    })

    return {
      status: 'success',
      latitude: position.coords.latitude,
      longitude: position.coords.longitude,
      accuracyMeters: position.coords.accuracy,
      timestamp: position.timestamp,
    }
  } catch (error) {
    console.warn('[location] Device location is unavailable:', error)
    return { status: 'unavailable' }
  }
}
