import FuelMapKit
import UIKit

/// Thin UIKit launcher executing Rust-generated navigation deeplinks with automatic HTTPS fallback.
@MainActor
enum NavigationLauncher {
    static func displayName(for app: FfiNavApp) -> String {
        switch app {
        case .appleMaps: "Apple Maps"
        case .googleMaps: "Google Maps"
        case .waze: "Waze"
        }
    }

    static func open(
        app: FfiNavApp,
        station: FfiStation,
        formattedAddress: String?,
        engine: FuelMapEngine
    ) {
        let target = FfiNavTarget(
            latitude: station.latitude,
            longitude: station.longitude,
            label: station.name,
            address: formattedAddress
        )
        guard let links = try? engine.buildNavigationLinks(target: target),
              let entry = links.first(where: { $0.app == app })
        else {
            return
        }
        if let nativeURL = URL(string: entry.nativeUrl),
           UIApplication.shared.canOpenURL(nativeURL)
        {
            UIApplication.shared.open(nativeURL)
        } else if let fallbackURL = URL(string: entry.fallbackUrl) {
            UIApplication.shared.open(fallbackURL)
        }
    }
}
