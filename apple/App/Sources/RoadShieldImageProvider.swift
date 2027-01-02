import FuelMapKit
import MapLibreKit

/// Thread-safe `MapLibreKit.MobileImageProvider` serving OSM Americana highway shields
/// directly inside `maplibre-rs`'s tile workers without mutating the map style or triggering
/// symbol tile reloads.
final class RoadShieldImageProvider: MobileImageProvider, @unchecked Sendable {
    private let engine: FuelMapEngine

    init(engine: FuelMapEngine) {
        self.engine = engine
    }

    func provideImage(id: String, pixelRatio: Float) -> ProvidedImageOutcome {
        guard let sprite = engine.renderRoadShield(
            imageId: "roadshield:\(id)",
            pixelRatio: pixelRatio
        ) else {
            return .absent
        }
        return .ready(image: ProvidedSpriteImage(
            width: sprite.width,
            height: sprite.height,
            rgba: sprite.rgba,
            pixelRatio: sprite.pixelRatio,
            sdf: false,
            anchorX: nil,
            anchorY: nil
        ))
    }
}
