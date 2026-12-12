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

            switch status {
            case .notDetermined:
                self.pendingPermissionInvokes.append(invoke)
                self.locationManager.requestWhenInUseAuthorization()
            case .authorizedAlways, .authorizedWhenInUse:
                invoke.resolve(true)
            case .denied, .restricted:
                invoke.resolve(false)
            @unknown default:
                invoke.resolve(false)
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

        let granted = status == .authorizedAlways || status == .authorizedWhenInUse
        let requests = pendingPermissionInvokes
        pendingPermissionInvokes.removeAll()

        for request in requests {
            request.resolve(granted)
        }
    }
}

@_cdecl("init_plugin_location_settings")
func initPlugin() -> Plugin {
    LocationSettingsPlugin()
}
