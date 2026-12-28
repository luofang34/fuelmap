import CoreLocation
import FuelMapKit
import MapLibreKit
import SwiftUI

struct FuelMapRootView: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass

    @State private var selectedFuels: Set<FfiFuelType> = [.e85, .e15, .e50, .biodiesel, .renewableDiesel]
    @State private var publicOnly = true
    @State private var open24hOnly = false
    @State private var projection: FfiMapProjection = .globe
    @State private var offlineMode = false
    @State private var enable3DTerrain = false
    @State private var followMode: FfiCameraFollowMode = .free
    @State private var mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
    @State private var selectedStation: FfiStation?
    @State private var showBlendCalculator = false
    @State private var showOfflinePacks = false
    @State private var engine: FuelMapEngine?
    @State private var mapController: MapController?
    @StateObject private var locationTracker = DeviceLocationTracker()

    private let syncClient = SnapshotSyncClient()

    var body: some View {
        GeometryReader { geo in
            ZStack(alignment: .top) {
                if let mapController {
                    MapLibreView(
                        controller: mapController,
                        padding: mapPadding,
                        onTapFeatures: { hitJSON in handleFeatureTap(hitJSON) },
                        onUserInteraction: {
                            if followMode != .free {
                                followMode = .free
                                mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
                            }
                        }
                    )
                    .ignoresSafeArea()
                } else {
                    ContentUnavailableView(
                        "Loading FuelMap",
                        systemImage: "fuelpump",
                        description: Text("Preparing offline station catalog and globe map.")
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

                VStack {
                    Spacer()
                    HStack {
                        Spacer()
                        mapControlsColumn(viewportHeight: Double(geo.size.height))
                            .padding(.trailing, 14)
                            .padding(.bottom, 28)
                    }
                }
            }
            .onChange(of: locationTracker.latestFix) { _, fix in
                applyLocationUpdate(fix, viewportHeight: Double(geo.size.height))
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
        .sheet(isPresented: $showOfflinePacks) {
            if let engine {
                OfflinePacksSheet(
                    engine: engine,
                    offlineMode: $offlineMode,
                    enable3DTerrain: $enable3DTerrain,
                    onPacksChanged: { applyResolvedStyle() }
                )
                .presentationDetents([.medium, .large])
            }
        }
        .task {
            await bootstrap()
        }
        .onChange(of: colorScheme) { _, _ in applyResolvedStyle() }
        .onChange(of: selectedFuels) { _, _ in refreshMarkers() }
        .onChange(of: publicOnly) { _, _ in refreshMarkers() }
        .onChange(of: open24hOnly) { _, _ in refreshMarkers() }
    }

    private func mapControlsColumn(viewportHeight: Double) -> some View {
        VStack(spacing: 10) {
            Button {
                toggleProjection()
            } label: {
                Image(systemName: projection == .globe ? "globe.americas.fill" : "map")
                    .frame(width: 42, height: 42)
                    .background(.regularMaterial, in: Circle())
            }
            .accessibilityLabel("Toggle globe or flat projection")

            Button {
                enable3DTerrain.toggle()
                applyResolvedStyle()
            } label: {
                Image(systemName: enable3DTerrain ? "mountain.2.fill" : "mountain.2")
                    .frame(width: 42, height: 42)
                    .background(.regularMaterial, in: Circle())
            }
            .accessibilityLabel("Toggle 3D topographic terrain")

            Button {
                showOfflinePacks = true
            } label: {
                Image(systemName: offlineMode ? "internaldrive.fill" : "arrow.down.circle")
                    .frame(width: 42, height: 42)
                    .background(.regularMaterial, in: Circle())
            }
            .accessibilityLabel("Offline topo maps")

            Button {
                cycleFollowMode(viewportHeight: viewportHeight)
            } label: {
                Image(systemName: followModeIcon)
                    .frame(width: 42, height: 42)
                    .background(.regularMaterial, in: Circle())
            }
            .accessibilityLabel("Cycle driving follow mode")
        }
    }

    private var followModeIcon: String {
        switch followMode {
        case .free: "location"
        case .followNorthUp: "location.fill"
        case .drivingCourseUp: "location.north.line.fill"
        }
    }

    private func toggleProjection() {
        projection = (projection == .globe) ? .mercator : .globe
        guard let mapController else { return }
        let target: MapLibreKit.MapProjection = (projection == .globe) ? .globe : .mercator
        try? mapController.setProjection(projection: target)
    }

    private func cycleFollowMode(viewportHeight: Double) {
        switch followMode {
        case .free:
            followMode = .followNorthUp
            locationTracker.start()
        case .followNorthUp:
            followMode = .drivingCourseUp
            locationTracker.start()
        case .drivingCourseUp:
            followMode = .free
            mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
        }
        applyLocationUpdate(locationTracker.latestFix, viewportHeight: viewportHeight)
    }

    private func applyLocationUpdate(_ fix: FfiLocationFix?, viewportHeight: Double) {
        guard let engine, let mapController, let fix else { return }
        if let geojson = try? engine.userLocationGeojson(fix: fix) {
            try? mapController.setGeojsonSourceAsync(sourceId: "user_location", geojsonJson: geojson)
        }
        let currentCam = try? mapController.camera()
        if let target = engine.computeDrivingCamera(
            fix: fix,
            mode: followMode,
            viewportHeightPx: viewportHeight,
            fallbackZoom: currentCam?.zoom ?? 14.0,
            fallbackBearingDeg: currentCam?.bearingDeg ?? 0.0
        ) {
            mapPadding = EdgePadding(top: 0, right: 0, bottom: target.paddingBottom, left: 0)
            try? mapController.flyTo(
                camera: CameraPose(
                    latitude: target.latitude,
                    longitude: target.longitude,
                    zoom: target.zoom,
                    bearingDeg: target.bearingDeg,
                    pitchDeg: target.pitchDeg
                ),
                durationMs: 350
            )
        }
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
        let styleJSON = resolveStyleJSON(engine: createdEngine, theme: theme)
        let cacheDir = supportDir.appendingPathComponent("tile-cache").path
        let controller = try? MapController(
            config: MapConfig(width: 800, height: 1200, pixelRatio: 2.0, cacheDir: cacheDir, maxPitchDeg: 70.0),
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

        if !offlineMode {
            _ = try? await syncClient.refreshIfNeeded(engine: createdEngine, targetSQLiteURL: catalogURL)
            refreshMarkers()
        }
    }

    private func resolveStyleJSON(engine: FuelMapEngine, theme: FfiMapTheme) -> String {
        if let cfg = try? engine.resolveStyleConfig(
            theme: theme,
            projection: projection,
            onlineAvailable: !offlineMode,
            enable3dTerrain: enable3DTerrain
        ) {
            return engine.buildStyleJsonV2(config: cfg)
        }
        return engine.buildStyleJson(theme: theme, basemap: .openFreeMap, glyphsUrl: nil)
    }

    private func applyResolvedStyle() {
        guard let engine, let mapController else { return }
        let theme: FfiMapTheme = (colorScheme == .dark) ? .dark : .light
        let style = resolveStyleJSON(engine: engine, theme: theme)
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
              let mapController,
              let data = hitJSON.data(using: .utf8),
              let features = try? JSONSerialization.jsonObject(with: data) as? [[String: Any]],
              let first = features.first,
              let props = first["properties"] as? [String: Any]
        else {
            return
        }
        if props["point_count"] != nil,
           let geom = first["geometry"] as? [String: Any],
           let coords = geom["coordinates"] as? [Double],
           coords.count >= 2,
           let cam = try? mapController.camera()
        {
            try? mapController.flyTo(
                camera: CameraPose(
                    latitude: coords[1],
                    longitude: coords[0],
                    zoom: min(cam.zoom + 2.0, 14.0),
                    bearingDeg: cam.bearingDeg,
                    pitchDeg: cam.pitchDeg
                ),
                durationMs: 320
            )
            return
        }
        if let id = props["id"] as? String,
           let station = try? engine.getStation(id: id)
        {
            selectedStation = station
        }
    }
}

@MainActor
private final class DeviceLocationTracker: NSObject, ObservableObject, CLLocationManagerDelegate {
    @Published var latestFix: FfiLocationFix?
    private let manager = CLLocationManager()

    override init() {
        super.init()
        manager.delegate = self
        manager.desiredAccuracy = kCLLocationAccuracyBestForNavigation
    }

    func start() {
        manager.requestWhenInUseAuthorization()
        manager.startUpdatingLocation()
    }

    nonisolated func locationManager(_ manager: CLLocationManager, didUpdateLocations locations: [CLLocation]) {
        guard let loc = locations.last else { return }
        let fix = FfiLocationFix(
            latitude: loc.coordinate.latitude,
            longitude: loc.coordinate.longitude,
            courseDeg: loc.course >= 0 ? loc.course : nil,
            speedMps: loc.speed >= 0 ? loc.speed : nil,
            horizontalAccuracyM: loc.horizontalAccuracy >= 0 ? loc.horizontalAccuracy : nil
        )
        Task { @MainActor [weak self] in
            self?.latestFix = fix
        }
    }
}

extension FfiStation: @retroactive Identifiable {}
