package com.plugin.locationsettings

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.location.LocationManager
import android.os.Build
import android.provider.Settings
import app.tauri.PermissionState
import app.tauri.annotation.Command
import app.tauri.annotation.Permission
import app.tauri.annotation.PermissionCallback
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin

@TauriPlugin(
    permissions = [
        Permission(
            strings = [
                Manifest.permission.ACCESS_FINE_LOCATION,
                Manifest.permission.ACCESS_COARSE_LOCATION
            ],
            alias = "location"
        ),
        Permission(
            strings = [Manifest.permission.ACCESS_COARSE_LOCATION],
            alias = "coarseLocation"
        )
    ]
)
class LocationSettingsPlugin(
    private val activity: Activity,
) : Plugin(activity) {

    @Command
    fun openLocationSettings(invoke: Invoke) {
        try {
            val intent = Intent(Settings.ACTION_LOCATION_SOURCE_SETTINGS)
            activity.startActivity(intent)
            invoke.resolve()
        } catch (error: Exception) {
            invoke.reject("Unable to open Location settings.")
        }
    }

    /**
     * Requests the Android runtime permission without first checking the
     * device-wide Location Services switch. Android can show this permission
     * prompt independently of whether Location Services are currently enabled.
     */
    @Command
    fun requestLocationPermission(invoke: Invoke) {
        requestPermissionForAlias("location", invoke, "locationPermissionCallback")
    }

    @PermissionCallback
    private fun locationPermissionCallback(invoke: Invoke) {
        val fineOrCombinedLocation = getPermissionState("location") == PermissionState.GRANTED
        val coarseLocation = getPermissionState("coarseLocation") == PermissionState.GRANTED
        invoke.resolveObject(
            if (fineOrCombinedLocation || coarseLocation) "granted" else "denied"
        )
    }

    /**
     * Checks the device-wide Location Services switch separately from the
     * application's runtime permission state.
     */
    @Command
    fun isLocationServicesEnabled(invoke: Invoke) {
        val locationManager =
            activity.getSystemService(Context.LOCATION_SERVICE) as LocationManager

        val enabled = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            locationManager.isLocationEnabled
        } else {
            locationManager.isProviderEnabled(LocationManager.GPS_PROVIDER) ||
                locationManager.isProviderEnabled(LocationManager.NETWORK_PROVIDER)
        }

        invoke.resolveObject(enabled)
    }
}
