export declare function openLocationSettings(): Promise<void>;
export type LocationPermissionResult = 'granted' | 'denied' | 'services-disabled';
export declare function requestLocationPermission(): Promise<LocationPermissionResult>;
export declare function isLocationServicesEnabled(): Promise<boolean>;
