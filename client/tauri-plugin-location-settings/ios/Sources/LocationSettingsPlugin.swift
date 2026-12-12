import CoreLocation
import Tauri
import UIKit

class LocationSettingsPlugin: Plugin, CLLocationManagerDelegate {
    private let locationManager = CLLocationManager()
    private var pendingPermissionInvokes: [Invoke] = []

    override init() {
        super.init()
        locationManager.delegate = self
    }

    @objc public func openLocationSettings(_ invoke: Invoke) throws {
        guard let url = URL(string: UIApplication.openSettingsURLString) else {
            invoke.reject("Unable to open Barberaus app settings.")
            return
        }

        DispatchQueue.main.async {
            UIApplication.shared.open(url, options: [:]) { opened in
                if opened {
                    invoke.resolve()
                } else {
                    invoke.reject("Unable to open Barberaus app settings.")
                }
            }
        }
    }

    /// Requests When-In-Use authorization without checking the system-wide
    /// Location Services switch. The app checks that switch in a separate call.
    @objc public func requestLocationPermission(_ invoke: Invoke) throws {
        DispatchQueue.main.async {
            let status = self.locationManager.authorizationStatus

            // iOS reports .denied when the device-wide Location Services
            // switch is off. In that state iOS can't present the app-specific
            // authorization sheet until the user enables the global switch.
            guard CLLocationManager.locationServicesEnabled() else {
                invoke.resolve("services-disabled")
                return
            }

            switch status {
            case .notDetermined:
                self.pendingPermissionInvokes.append(invoke)
                self.locationManager.requestWhenInUseAuthorization()
            case .authorizedAlways, .authorizedWhenInUse:
                invoke.resolve("granted")
            case .denied, .restricted:
                invoke.resolve("denied")
            @unknown default:
                invoke.resolve("denied")
            }
        }
    }

    @objc public func isLocationServicesEnabled(_ invoke: Invoke) throws {
        let enabled = CLLocationManager.locationServicesEnabled()
        invoke.resolve(enabled)
    }

    func locationManagerDidChangeAuthorization(_ manager: CLLocationManager) {
        let status = manager.authorizationStatus
        guard status != .notDetermined else { return }

        let result: String
        if status == .authorizedAlways || status == .authorizedWhenInUse {
            result = "granted"
        } else if !CLLocationManager.locationServicesEnabled() {
            result = "services-disabled"
        } else {
            result = "denied"
        }

        let requests = pendingPermissionInvokes
        pendingPermissionInvokes.removeAll()

        for request in requests {
            request.resolve(result)
        }
    }
}

@_cdecl("init_plugin_location_settings")
func initPlugin() -> Plugin {
    LocationSettingsPlugin()
}
