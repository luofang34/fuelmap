import FuelMapKit
import MapLibreKit
import SwiftUI

struct FuelMapRootView: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass

    @State private var selectedFuels: Set<FfiFuelType> = [.e85, .e15, .e50, .biodiesel, .renewableDiesel]
    @State private var publicOnly = true
    @State private var open24hOnly = false
    @State private var selectedStation: FfiStation?
    @State private var showBlendCalculator = false
    @State private var engine: FuelMapEngine?
    @State private var mapController: MapController?

    private let syncClient = SnapshotSyncClient()

    var body: some View {
        ZStack(alignment: .top) {
            if let mapController {
                MapLibreView(controller: mapController) { hitJSON in
                    handleFeatureTap(hitJSON)
                }
                .ignoresSafeArea()
            } else {
                ContentUnavailableView(
                    "Loading FuelMap",
                    systemImage: "fuelpump",
                    description: Text("Preparing offline station catalog and vector map.")
                )
            }

            VStack(spacing: 10) {
                HStack {
                    FuelFilterBar(
                        selectedFuels: $selectedFuels,
                        publicOnly: $publicOnly,
                        open24hOnly: $open24hOnly
                    )
                    Button {
                        showBlendCalculator = true
                    } label: {
                        Image(systemName: "slider.horizontal.3")
                            .padding(10)
                            .background(.regularMaterial, in: Circle())
                    }
                    .accessibilityLabel("Ethanol blend calculator")
                }
                .padding(.horizontal)
                .padding(.top, 8)
            }
        }
        .sheet(item: $selectedStation) { station in
            if let engine {
                StationDetailSheet(station: station, engine: engine)
                    .presentationDetents(horizontalSizeClass == .compact ? [.medium, .large] : [.large])
            }
        }
        .sheet(isPresented: $showBlendCalculator) {
            if let engine {
                BlendCalculatorSheet(engine: engine)
                    .presentationDetents([.medium, .large])
            }
        }
        .task {
            await bootstrap()
        }
        .onChange(of: colorScheme) { _, newScheme in
            updateMapTheme(newScheme)
        }
        .onChange(of: selectedFuels) { _, _ in refreshMarkers() }
        .onChange(of: publicOnly) { _, _ in refreshMarkers() }
        .onChange(of: open24hOnly) { _, _ in refreshMarkers() }
    }

    private func bootstrap() async {
        let supportDir = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        try? FileManager.default.createDirectory(at: supportDir, withIntermediateDirectories: true)
        let catalogURL = supportDir.appendingPathComponent("stations.sqlite")
        let userURL = supportDir.appendingPathComponent("user.sqlite")

        guard let createdEngine = try? FuelMapEngine(
            catalogPath: FileManager.default.fileExists(atPath: catalogURL.path) ? catalogURL.path : nil,
            userDbPath: userURL.path
        ) else {
            return
        }
        engine = createdEngine

        let theme: FfiMapTheme = (colorScheme == .dark) ? .dark : .light
        let styleJSON = createdEngine.buildStyleJson(theme: theme, basemap: .openFreeMap, glyphsUrl: nil)
        let cacheDir = supportDir.appendingPathComponent("tile-cache").path
        let controller = try? MapController(
            config: MapConfig(width: 800, height: 1200, pixelRatio: 2.0, cacheDir: cacheDir, maxPitchDeg: 60.0),
            styleJson: styleJSON
        )
        if let controller {
            for sprite in createdEngine.pinSprites() {
                try? controller.addImageRgba8(
                    imageId: sprite.id,
                    width: sprite.width,
                    height: sprite.height,
                    rgba: sprite.rgba,
                    pixelRatio: sprite.pixelRatio,
                    sdf: false
                )
            }
        }
        mapController = controller
        refreshMarkers()

        _ = try? await syncClient.refreshIfNeeded(engine: createdEngine, targetSQLiteURL: catalogURL)
        refreshMarkers()
    }

    private func updateMapTheme(_ scheme: ColorScheme) {
        guard let engine, let mapController else { return }
        let theme: FfiMapTheme = (scheme == .dark) ? .dark : .light
        let style = engine.buildStyleJson(theme: theme, basemap: .openFreeMap, glyphsUrl: nil)
        try? mapController.setStyleJson(styleJson: style)
        refreshMarkers()
    }

    private func refreshMarkers() {
        guard let engine, let mapController else { return }
        let filter = FfiStationFilter(
            fuelTypes: Array(selectedFuels),
            publicOnly: publicOnly,
            availableOnly: false,
            open24hOnly: open24hOnly,
            blenderPumpOnly: false,
            searchQuery: nil
        )
        let bounds = FfiGeoBounds(south: 18.0, west: -172.0, north: 72.0, east: -50.0)
        if let geojson = try? engine.queryBboxGeojson(bounds: bounds, filter: filter, limit: 10000) {
            try? mapController.setGeojsonSourceAsync(sourceId: "fuel_stations", geojsonJson: geojson)
        }
    }

    private func handleFeatureTap(_ hitJSON: String) {
        guard let engine,
              let data = hitJSON.data(using: .utf8),
              let features = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]],
              let first = features.first,
              let props = first["properties"] as? [String: Any],
              let id = props["id"] as? String,
              let station = try? engine.getStation(id: id)
        else {
            return
        }
        selectedStation = station
    }
}

extension FfiStation: @retroactive Identifiable {}
