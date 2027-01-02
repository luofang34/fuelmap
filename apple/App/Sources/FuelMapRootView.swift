import CoreLocation
import FuelMapKit
import MapLibreKit
import SwiftUI

struct FuelMapRootView: View {
    @Environment(\.colorScheme) private var colorScheme
    @Environment(\.horizontalSizeClass) private var horizontalSizeClass
    @Environment(\.displayScale) private var displayScale

    @State private var selectedFuels: Set<FfiFuelType> = [.e85, .e15, .e50, .biodiesel, .renewableDiesel]
    @State private var publicOnly = true
    @State private var open24hOnly = false
    @State private var projection: FfiMapProjection = .verticalPerspective
    @State private var offlineMode = false
    @State private var enable3DTerrain = false
    @State private var followMode: FfiCameraFollowMode = .free
    @State private var mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
    @State private var isSearchExpanded = false
    @State private var isLayersOpen = false
    @State private var selectedStation: FfiStation?
    @State private var showBlendCalculator = false
    @State private var showOfflinePacks = false
    @State private var engine: FuelMapEngine?
    @State private var mapController: MapController?
    @State private var gestureBridge = MapLibreGestureBridge(northLocked: true)
    @State private var isNorthLocked = true
    @State private var liveOrientation = LiveMapOrientation()
    @State private var requestedShieldIds: Set<String> = []
    @StateObject private var locationTracker = DeviceLocationTracker()
    @Namespace private var topChromeNamespace

    private let syncClient = SnapshotSyncClient()

    var body: some View {
        GeometryReader { geo in
            let isCompact = FuelLayoutMetrics.isCompact(width: geo.size.width)
            let inset = FuelLayoutMetrics.edgeInset(width: geo.size.width)
            let circleSize = FuelLayoutMetrics.mapCircleSize(width: geo.size.width)
            let topRowHeight: CGFloat = isCompact ? FuelLayoutMetrics.compactButtonSize : 46
            let trailingSafe = geo.safeAreaInsets.trailing
            let hasTrailingStatusPill = trailingSafe >= 36

            ZStack {
                if let mapController {
                    MapLibreView(
                        controller: mapController,
                        padding: mapPadding,
                        gestureBridge: gestureBridge,
                        is3DTerrainEnabled: enable3DTerrain,
                        onTapFeatures: { hitJSON in handleFeatureTap(hitJSON) },
                        onTapBlankMap: { dismissTransientPanels() },
                        onUserInteraction: {
                            dismissTransientPanels()
                            if followMode != .free {
                                followMode = .free
                                mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
                            }
                        },
                        onCameraChanged: { pose in
                            liveOrientation.update(from: pose)
                        },
                        onMissingImages: { ids in
                            handleMissingImages(ids)
                        },
                        onNorthLockChanged: { locked in
                            isNorthLocked = locked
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

                // Overlay 1: Top chrome bar (Search + Filter chips) spans the safe top width.
                VStack {
                    topChromeRow(isCompact: isCompact)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, inset)
                        .padding(.top, 6)
                    Spacer()
                }

                // Overlay 2: Floating map controls placed directly below the trailing vertical
                // status pill on iPhone Duo, or directly below the top chrome row elsewhere.
                if hasTrailingStatusPill {
                    let pillTrailingPad = max((trailingSafe - circleSize) * 0.5, 6)
                    FuelMapControlsCluster(
                        liveOrientation: liveOrientation,
                        gestureBridge: gestureBridge,
                        circleSize: circleSize,
                        colorScheme: colorScheme,
                        isNorthLocked: isNorthLocked,
                        followMode: $followMode,
                        projection: $projection,
                        enable3DTerrain: $enable3DTerrain,
                        offlineMode: $offlineMode,
                        isLayersOpen: $isLayersOpen,
                        onCycleFollowMode: { cycleFollowMode(viewportHeight: Double(geo.size.height)) },
                        onResetCourseUpToNorth: { resetCourseUpToNorth(viewportHeight: Double(geo.size.height)) },
                        onProjectionChanged: { next in switchProjection(to: next) },
                        onStyleSettingsChanged: { applyResolvedStyle() },
                        onOpenOfflinePacks: { showOfflinePacks = true },
                        onOpenBlendCalculator: { showBlendCalculator = true }
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                    .padding(.top, 162)
                    .padding(.trailing, pillTrailingPad)
                    .ignoresSafeArea(.container, edges: [.top, .trailing])
                } else {
                    FuelMapControlsCluster(
                        liveOrientation: liveOrientation,
                        gestureBridge: gestureBridge,
                        circleSize: circleSize,
                        colorScheme: colorScheme,
                        isNorthLocked: isNorthLocked,
                        followMode: $followMode,
                        projection: $projection,
                        enable3DTerrain: $enable3DTerrain,
                        offlineMode: $offlineMode,
                        isLayersOpen: $isLayersOpen,
                        onCycleFollowMode: { cycleFollowMode(viewportHeight: Double(geo.size.height)) },
                        onResetCourseUpToNorth: { resetCourseUpToNorth(viewportHeight: Double(geo.size.height)) },
                        onProjectionChanged: { next in switchProjection(to: next) },
                        onStyleSettingsChanged: { applyResolvedStyle() },
                        onOpenOfflinePacks: { showOfflinePacks = true },
                        onOpenBlendCalculator: { showBlendCalculator = true }
                    )
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                    .padding(.top, 6 + topRowHeight + 10)
                    .padding(.trailing, inset)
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

    @ViewBuilder
    private func topChromeRow(isCompact: Bool) -> some View {
        HStack(alignment: .top, spacing: 8) {
            FuelMapSearchBar(
                engine: engine,
                selectedFuels: selectedFuels,
                publicOnly: publicOnly,
                isCompact: isCompact,
                colorScheme: colorScheme,
                isExpanded: $isSearchExpanded,
                onSelectStation: { station in focusAndOpen(station) }
            )

            if !(isCompact && isSearchExpanded) {
                FuelFilterBar(
                    selectedFuels: $selectedFuels,
                    publicOnly: $publicOnly,
                    open24hOnly: $open24hOnly,
                    colorScheme: colorScheme,
                    onOpenBlendCalculator: { showBlendCalculator = true }
                )
                .frame(height: isCompact ? FuelLayoutMetrics.compactButtonSize : 46)
            }
        }
    }

    private func dismissTransientPanels() {
        if isSearchExpanded {
            withAnimation(.spring(response: 0.25, dampingFraction: 0.88)) {
                isSearchExpanded = false
            }
        }
        if isLayersOpen {
            withAnimation(.easeOut(duration: 0.16)) {
                isLayersOpen = false
            }
        }
    }

    private func switchProjection(to next: FfiMapProjection) {
        guard let mapController else { return }
        let target: MapLibreKit.MapProjection = (next == .mercator) ? .mercator : .verticalPerspective
        try? mapController.setProjection(projection: target)
        if let cam = try? mapController.camera() {
            liveOrientation.update(from: cam)
        }
    }

    private func cycleFollowMode(viewportHeight: Double) {
        switch followMode {
        case .free:
            followMode = .followNorthUp
            isNorthLocked = true
            gestureBridge.northLocked = true
            locationTracker.start()
        case .followNorthUp:
            followMode = .drivingCourseUp
            isNorthLocked = false
            gestureBridge.northLocked = false
            locationTracker.start()
        case .drivingCourseUp:
            followMode = .free
            isNorthLocked = true
            gestureBridge.northLocked = true
            mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
        }
        applyLocationUpdate(locationTracker.latestFix, viewportHeight: viewportHeight)
    }

    private func resetCourseUpToNorth(viewportHeight: Double) {
        followMode = .followNorthUp
        isNorthLocked = true
        gestureBridge.northLocked = true
        mapPadding = EdgePadding(top: 0, right: 0, bottom: 0, left: 0)
        gestureBridge.animateBearing(to: 0.0, duration: 0.34, lockNorthOnFinish: true)
        applyLocationUpdate(locationTracker.latestFix, viewportHeight: viewportHeight)
    }

    private func focusAndOpen(_ station: FfiStation) {
        if let mapController {
            let currentCam = try? mapController.camera()
            try? mapController.flyTo(
                camera: CameraPose(
                    latitude: station.latitude,
                    longitude: station.longitude,
                    zoom: max(currentCam?.zoom ?? 13.5, 13.5),
                    bearingDeg: currentCam?.bearingDeg ?? 0.0,
                    pitchDeg: currentCam?.pitchDeg ?? 0.0
                ),
                durationMs: 420
            )
        }
        selectedStation = station
    }

    private func applyLocationUpdate(_ fix: FfiLocationFix?, viewportHeight: Double) {
        guard let engine, let mapController, let fix else { return }
        if let geojson = try? engine.userLocationGeojson(fix: fix) {
            try? mapController.setGeojsonSourceAsync(sourceId: "user_location", geojsonJson: geojson)
        }
        guard followMode != .free else { return }
        let currentCam = try? mapController.camera()
        if let target = engine.computeDrivingCamera(
            fix: fix,
            mode: followMode,
            viewportHeightPx: viewportHeight,
            fallbackZoom: currentCam?.zoom ?? 14.0,
            fallbackBearingDeg: currentCam?.bearingDeg ?? 0.0
        ) {
            let bearing = (followMode == .followNorthUp) ? 0.0 : target.bearingDeg
            let pitch = (followMode == .followNorthUp) ? 0.0 : target.pitchDeg
            mapPadding = EdgePadding(top: 0, right: 0, bottom: target.paddingBottom, left: 0)
            try? mapController.flyTo(
                camera: CameraPose(
                    latitude: target.latitude,
                    longitude: target.longitude,
                    zoom: target.zoom,
                    bearingDeg: bearing,
                    pitchDeg: pitch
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
            config: MapConfig(width: 800, height: 1200, pixelRatio: 2.0, cacheDir: cacheDir, maxPitchDeg: 75.0),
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
        requestedShieldIds.removeAll()
        try? mapController.setStyleJson(styleJson: style)
        for sprite in engine.pinSprites() {
            try? mapController.addImageRgba8(
                imageId: sprite.id,
                width: sprite.width,
                height: sprite.height,
                rgba: sprite.rgba,
                pixelRatio: sprite.pixelRatio,
                sdf: false
            )
        }
        refreshMarkers()
    }

    private func handleMissingImages(_ ids: [String]) {
        guard let engine, let mapController else { return }
        let pending = ids.filter { id in
            id.hasPrefix("roadshield:") && requestedShieldIds.insert(id).inserted
        }
        guard !pending.isEmpty else { return }
        let dpr = Float(displayScale)
        Task.detached(priority: .userInitiated) {
            for id in pending {
                guard let sprite = engine.renderRoadShield(imageId: id, pixelRatio: dpr) else {
                    continue
                }
                try? mapController.addImageRgba8(
                    imageId: sprite.id,
                    width: sprite.width,
                    height: sprite.height,
                    rgba: sprite.rgba,
                    pixelRatio: sprite.pixelRatio,
                    sdf: false
                )
            }
        }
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
        dismissTransientPanels()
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
