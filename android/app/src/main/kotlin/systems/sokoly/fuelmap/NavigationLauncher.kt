package systems.sokoly.fuelmap

import android.content.Context
import android.content.Intent
import android.net.Uri
import uniffi.fuelmap_ffi.FfiNavApp
import uniffi.fuelmap_ffi.FfiNavTarget
import uniffi.fuelmap_ffi.FfiStation
import uniffi.fuelmap_ffi.FuelMapEngine

/**
 * Thin Android intent launcher executing Rust-generated navigation deeplinks with fallback.
 */
object NavigationLauncher {
    fun displayName(app: FfiNavApp): String = when (app) {
        FfiNavApp.GOOGLE_MAPS -> "Google Maps"
        FfiNavApp.WAZE -> "Waze"
        FfiNavApp.APPLE_MAPS -> "Web Maps"
    }

    fun open(
        context: Context,
        app: FfiNavApp,
        station: FfiStation,
        engine: FuelMapEngine,
    ) {
        val address = engine.formatStationAddress(station.id).ifBlank { null }
        val target = FfiNavTarget(
            latitude = station.latitude,
            longitude = station.longitude,
            label = station.name,
            address = address,
        )
        val links = runCatching { engine.buildNavigationLinks(target) }.getOrNull() ?: return
        val entry = links.firstOrNull { it.app == app } ?: return
        val preferredUri = if (app == FfiNavApp.APPLE_MAPS) entry.fallbackUrl else entry.nativeUrl
        val candidates = listOf(preferredUri, entry.fallbackUrl, "geo:${station.latitude},${station.longitude}?q=${Uri.encode(station.name)}")
        for (raw in candidates) {
            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(raw)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            if (intent.resolveActivity(context.packageManager) != null) {
                context.startActivity(intent)
                return
            }
        }
    }
}
