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
    const permission = await requestLocationPermission()

    if (permission === 'denied') {
      return { status: 'permission-denied' }
    }

    // On iOS, global Location Services being off prevents the separate
    // app-authorization sheet from being presented. The native bridge reports
    // that separately so the user can enable the system switch first.
    if (permission === 'services-disabled') {
      return { status: 'services-disabled' }
    }

    // On Android the app permission can be granted while the global switch is
    // off, so inspect the device setting only after the permission request.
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
