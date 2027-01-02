package systems.sokoly.fuelmap

import uniffi.fuelmap_ffi.FuelMapEngine
import uniffi.maplibre_mobile.MobileImageProvider
import uniffi.maplibre_mobile.ProvidedImageOutcome
import uniffi.maplibre_mobile.ProvidedSpriteImage

/**
 * Thin `MobileImageProvider` serving OSM Americana highway shields directly inside
 * `maplibre-rs` tile workers without mutating the style or reloading symbol tiles.
 */
class RoadShieldImageProvider(
    private val engine: FuelMapEngine,
) : MobileImageProvider {
    override fun provideImage(id: String, pixelRatio: Float): ProvidedImageOutcome {
        val sprite = engine.renderRoadShield("roadshield:$id", pixelRatio)
            ?: return ProvidedImageOutcome.Absent
        return ProvidedImageOutcome.Ready(
            image = ProvidedSpriteImage(
                width = sprite.width,
                height = sprite.height,
                rgba = sprite.rgba,
                pixelRatio = sprite.pixelRatio,
                sdf = false,
                anchorX = null,
                anchorY = null,
            ),
        )
    }
}
