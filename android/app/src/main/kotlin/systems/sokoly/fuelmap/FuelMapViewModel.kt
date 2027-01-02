package systems.sokoly.fuelmap

import android.Manifest
import android.app.Application
import android.content.Context
import android.content.pm.PackageManager
import android.location.Location
import android.location.LocationListener
import android.location.LocationManager
import androidx.core.content.ContextCompat
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import java.io.File
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.maplibre_rs.mobile.MapLibreGestureBridge
import systems.sokoly.fuelmap.kit.OfflinePackSyncClient
import systems.sokoly.fuelmap.kit.SnapshotSyncClient
import uniffi.fuelmap_ffi.FfiCameraFollowMode
import uniffi.fuelmap_ffi.FfiFuelDescriptor
import uniffi.fuelmap_ffi.FfiFuelType
import uniffi.fuelmap_ffi.FfiInstalledOfflinePack
import uniffi.fuelmap_ffi.FfiLocationFix
import uniffi.fuelmap_ffi.FfiMapProjection
import uniffi.fuelmap_ffi.FfiMapTapTarget
import uniffi.fuelmap_ffi.FfiMapTheme
import uniffi.fuelmap_ffi.FfiOfflinePackDescriptor
import uniffi.fuelmap_ffi.FfiStation
import uniffi.fuelmap_ffi.FfiStationFilter
import uniffi.fuelmap_ffi.FuelMapEngine
import uniffi.maplibre_mobile.CameraPose
import uniffi.maplibre_mobile.EdgePadding
import uniffi.maplibre_mobile.MapConfig
import uniffi.maplibre_mobile.MapController
import uniffi.maplibre_mobile.MapProjection

enum class InspectorSheet { None, Blend, Offline }

data class FuelMapUiState(
    val isReady: Boolean = false,
    val darkMode: Boolean = true,
    val fuelDescriptors: List<FfiFuelDescriptor> = emptyList(),
    val selectedFuels: Set<FfiFuelType> = emptySet(),
    val publicOnly: Boolean = true,
    val open24hOnly: Boolean = false,
    val projection: FfiMapProjection = FfiMapProjection.VERTICAL_PERSPECTIVE,
    val offlineMode: Boolean = false,
    val enable3DTerrain: Boolean = false,
    val followMode: FfiCameraFollowMode = FfiCameraFollowMode.FREE,
    val isNorthLocked: Boolean = true,
    val bearingDeg: Double = 0.0,
    val pitchDeg: Double = 0.0,
    val zoom: Double = 2.5,
    val selectedStation: FfiStation? = null,
    val activeSheet: InspectorSheet = InspectorSheet.None,
    val isLayersOpen: Boolean = false,
    val installedPacks: List<FfiInstalledOfflinePack> = emptyList(),
    val availablePacks: List<FfiOfflinePackDescriptor> = emptyList(),
    val busyPackId: String? = null,
    val packError: String? = null,
)

class FuelMapViewModel(application: Application) : AndroidViewModel(application), LocationListener {
    private val _uiState = MutableStateFlow(FuelMapUiState())
    val uiState: StateFlow<FuelMapUiState> = _uiState.asStateFlow()

    var engine: FuelMapEngine? = null
        private set
    var mapController: MapController? = null
        private set
    val gestureBridge = MapLibreGestureBridge(northLocked = true)

    private var snapshotClient: SnapshotSyncClient? = null
    private var packClient: OfflinePackSyncClient? = null
    private val locationManager = application.getSystemService(Context.LOCATION_SERVICE) as? LocationManager
    private val supportDir = File(application.filesDir, "fuelmap").apply { mkdirs() }
    private val catalogFile = File(supportDir, "stations.sqlite")
    private val userDbFile = File(supportDir, "user.sqlite")
    private val packsDir = File(supportDir, "offline-packs").apply { mkdirs() }
    private val cacheDir = File(application.cacheDir, "tile-cache").apply { mkdirs() }
    private var viewportHeightPx: Double = 1200.0

    fun bootstrap(darkMode: Boolean) {
        if (engine != null) {
            if (_uiState.value.darkMode != darkMode) {
                _uiState.update { it.copy(darkMode = darkMode) }
                applyResolvedStyle()
            }
            return
        }
        viewModelScope.launch(Dispatchers.IO) {
            val createdEngine = runCatching {
                FuelMapEngine(
                    catalogPath = catalogFile.takeIf { it.exists() }?.absolutePath,
                    userDbPath = userDbFile.absolutePath,
                )
            }.getOrNull() ?: return@launch
            engine = createdEngine
            snapshotClient = SnapshotSyncClient(createdEngine.defaultSnapshotBaseUrl())
            packClient = OfflinePackSyncClient(createdEngine.defaultOfflinePacksBaseUrl())

            val descriptors = createdEngine.fuelDescriptors()
            val defaults = descriptors.filter { it.defaultEnabled }.map { it.fuel }.toSet()
            _uiState.update {
                it.copy(
                    darkMode = darkMode,
                    fuelDescriptors = descriptors,
                    selectedFuels = defaults,
                )
            }

            val styleJson = resolveStyleJson(createdEngine, darkMode)
            val controller = runCatching {
                MapController(
                    config = MapConfig(
                        width = 800u,
                        height = 1200u,
                        pixelRatio = getApplication<Application>().resources.displayMetrics.density.toDouble(),
                        cacheDir = cacheDir.absolutePath,
                        maxPitchDeg = 75.0,
                    ),
                    styleJson = styleJson,
                )
            }.getOrNull() ?: return@launch

            controller.registerImageProvider(
                namespace = "roadshield",
                generation = "americana-v1",
                provider = RoadShieldImageProvider(createdEngine),
            )
            mapController = controller
            refreshMarkers()
            reloadInstalledPacks()
            _uiState.update { it.copy(isReady = true) }

            if (!_uiState.value.offlineMode) {
                runCatching { snapshotClient?.refreshIfNeeded(createdEngine, catalogFile) }
                refreshMarkers()
            }
        }
    }

    fun setDarkMode(dark: Boolean) {
        if (_uiState.value.darkMode != dark) {
            _uiState.update { it.copy(darkMode = dark) }
            applyResolvedStyle()
        }
    }

    fun updateViewportHeight(heightPx: Double) {
        if (heightPx > 100.0) viewportHeightPx = heightPx
    }

    fun onCameraChanged(pose: CameraPose) {
        _uiState.update {
            it.copy(bearingDeg = pose.bearingDeg, pitchDeg = pose.pitchDeg, zoom = pose.zoom)
        }
    }

    fun onNorthLockChanged(locked: Boolean) {
        _uiState.update { it.copy(isNorthLocked = locked) }
    }

    fun onUserInteraction() {
        _uiState.update { state ->
            if (state.followMode != FfiCameraFollowMode.FREE) {
                runCatching { mapController?.setPadding(EdgePadding(0.0, 0.0, 0.0, 0.0)) }
                state.copy(followMode = FfiCameraFollowMode.FREE, isLayersOpen = false)
            } else {
                state.copy(isLayersOpen = false)
            }
        }
    }

    fun toggleFuel(fuel: FfiFuelType) {
        _uiState.update { state ->
            val next = if (fuel in state.selectedFuels) state.selectedFuels - fuel else state.selectedFuels + fuel
            state.copy(selectedFuels = next)
        }
        refreshMarkers()
    }

    fun togglePublicOnly() {
        _uiState.update { it.copy(publicOnly = !it.publicOnly) }
        refreshMarkers()
    }

    fun toggleOpen24h() {
        _uiState.update { it.copy(open24hOnly = !it.open24hOnly) }
        refreshMarkers()
    }

    fun setLayersOpen(open: Boolean) {
        _uiState.update { it.copy(isLayersOpen = open) }
    }

    fun setProjection(next: FfiMapProjection) {
        val ctrl = mapController ?: return
        _uiState.update { it.copy(projection = next) }
        val target = if (next == FfiMapProjection.MERCATOR) MapProjection.MERCATOR else MapProjection.VERTICAL_PERSPECTIVE
        runCatching { ctrl.setProjection(target) }
    }

    fun setOfflineMode(enabled: Boolean) {
        _uiState.update { it.copy(offlineMode = enabled) }
        applyResolvedStyle()
    }

    fun set3DTerrain(enabled: Boolean) {
        _uiState.update { it.copy(enable3DTerrain = enabled) }
        applyResolvedStyle()
    }

    fun cycleFollowMode() {
        val eng = engine ?: return
        val next = eng.nextFollowMode(_uiState.value.followMode)
        val lock = next != FfiCameraFollowMode.DRIVING_COURSE_UP
        gestureBridge.northLocked = lock
        _uiState.update { it.copy(followMode = next, isNorthLocked = lock) }
        if (next == FfiCameraFollowMode.FREE) {
            runCatching { mapController?.setPadding(EdgePadding(0.0, 0.0, 0.0, 0.0)) }
        } else {
            startLocationUpdates()
        }
    }

    fun resetToNorth() {
        gestureBridge.northLocked = true
        _uiState.update {
            it.copy(
                isNorthLocked = true,
                followMode = if (it.followMode == FfiCameraFollowMode.DRIVING_COURSE_UP) {
                    FfiCameraFollowMode.FOLLOW_NORTH_UP
                } else {
                    it.followMode
                },
            )
        }
        runCatching { mapController?.setPadding(EdgePadding(0.0, 0.0, 0.0, 0.0)) }
        gestureBridge.animateBearing(0.0, 0.34, lockNorthOnFinish = true)
    }

    fun handleFeatureTap(hitJson: String) {
        val eng = engine ?: return
        val ctrl = mapController ?: return
        val curZoom = runCatching { ctrl.camera().zoom }.getOrDefault(4.0)
        when (val target = eng.resolveFeatureTap(hitJson, curZoom)) {
            is FfiMapTapTarget.Cluster -> {
                val cam = runCatching { ctrl.camera() }.getOrNull()
                runCatching {
                    ctrl.flyTo(
                        CameraPose(
                            latitude = target.latitude,
                            longitude = target.longitude,
                            zoom = target.targetZoom,
                            bearingDeg = cam?.bearingDeg ?: 0.0,
                            pitchDeg = cam?.pitchDeg ?: 0.0,
                        ),
                        320u,
                    )
                }
            }

            is FfiMapTapTarget.Station -> {
                val st = runCatching { eng.getStation(target.stationId) }.getOrNull()
                _uiState.update { it.copy(selectedStation = st, activeSheet = InspectorSheet.None, isLayersOpen = false) }
            }

            FfiMapTapTarget.Empty -> Unit
        }
    }

    fun focusStation(station: FfiStation) {
        val ctrl = mapController
        if (ctrl != null) {
            val cam = runCatching { ctrl.camera() }.getOrNull()
            runCatching {
                ctrl.flyTo(
                    CameraPose(
                        latitude = station.latitude,
                        longitude = station.longitude,
                        zoom = maxOf(cam?.zoom ?: 13.5, 13.5),
                        bearingDeg = cam?.bearingDeg ?: 0.0,
                        pitchDeg = cam?.pitchDeg ?: 0.0,
                    ),
                    420u,
                )
            }
        }
        _uiState.update { it.copy(selectedStation = station, activeSheet = InspectorSheet.None) }
    }

    fun clearSelection() {
        _uiState.update { it.copy(selectedStation = null, activeSheet = InspectorSheet.None, isLayersOpen = false) }
    }

    fun openSheet(sheet: InspectorSheet) {
        _uiState.update { it.copy(activeSheet = sheet, selectedStation = null, isLayersOpen = false) }
        if (sheet == InspectorSheet.Offline) loadOfflineCatalog()
    }

    fun reloadInstalledPacks() {
        val eng = engine ?: return
        val packs = runCatching { eng.listOfflinePacks() }.getOrDefault(emptyList())
        _uiState.update { it.copy(installedPacks = packs) }
    }

    fun loadOfflineCatalog() {
        val eng = engine ?: return
        val client = packClient ?: return
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { client.fetchCatalog(eng) }
                .onSuccess { list -> _uiState.update { it.copy(availablePacks = list, packError = null) } }
                .onFailure { _uiState.update { it.copy(packError = "Could not refresh offline catalog while offline.") } }
        }
    }

    fun downloadPack(desc: FfiOfflinePackDescriptor) {
        val eng = engine ?: return
        val client = packClient ?: return
        _uiState.update { it.copy(busyPackId = desc.id, packError = null) }
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { client.downloadAndInstall(desc, eng, packsDir) }
                .onSuccess {
                    reloadInstalledPacks()
                    applyResolvedStyle()
                    _uiState.update { it.copy(busyPackId = null) }
                }
                .onFailure {
                    _uiState.update { it.copy(busyPackId = null, packError = "Failed to install ${desc.name}.") }
                }
        }
    }

    fun removePack(packId: String) {
        val eng = engine ?: return
        runCatching { eng.removeOfflinePack(packId) }
        reloadInstalledPacks()
        applyResolvedStyle()
    }

    fun currentFilter(): FfiStationFilter {
        val s = _uiState.value
        return FfiStationFilter(
            fuelTypes = s.selectedFuels.toList(),
            publicOnly = s.publicOnly,
            availableOnly = false,
            open24hOnly = s.open24hOnly,
            blenderPumpOnly = false,
            searchQuery = null,
        )
    }

    private fun resolveStyleJson(eng: FuelMapEngine, darkMode: Boolean): String {
        val theme = if (darkMode) FfiMapTheme.DARK else FfiMapTheme.LIGHT
        val s = _uiState.value
        val cfg = runCatching {
            eng.resolveStyleConfig(
                theme = theme,
                projection = s.projection,
                onlineAvailable = !s.offlineMode,
                enable3dTerrain = s.enable3DTerrain,
            )
        }.getOrNull()
        return if (cfg != null) eng.buildStyleJsonV2(cfg) else eng.buildStyleJson(theme, uniffi.fuelmap_ffi.FfiBasemapSource.OpenFreeMap, null)
    }

    private fun applyResolvedStyle() {
        val eng = engine ?: return
        val ctrl = mapController ?: return
        val json = resolveStyleJson(eng, _uiState.value.darkMode)
        runCatching { ctrl.setStyleJson(json) }
        refreshMarkers()
    }

    private fun refreshMarkers() {
        val eng = engine ?: return
        val ctrl = mapController ?: return
        viewModelScope.launch(Dispatchers.IO) {
            val geojson = runCatching { eng.queryDefaultStationsGeojson(currentFilter()) }.getOrNull() ?: return@launch
            runCatching { ctrl.setGeojsonSourceAsync("fuel_stations", geojson) }
        }
    }

    private fun startLocationUpdates() {
        val ctx = getApplication<Application>()
        val fine = ContextCompat.checkSelfPermission(ctx, Manifest.permission.ACCESS_FINE_LOCATION) == PackageManager.PERMISSION_GRANTED
        val coarse = ContextCompat.checkSelfPermission(ctx, Manifest.permission.ACCESS_COARSE_LOCATION) == PackageManager.PERMISSION_GRANTED
        if (!fine && !coarse) return
        runCatching {
            locationManager?.requestLocationUpdates(LocationManager.GPS_PROVIDER, 1000L, 2f, this)
        }
    }

    override fun onLocationChanged(location: Location) {
        val eng = engine ?: return
        val ctrl = mapController ?: return
        val fix = FfiLocationFix(
            latitude = location.latitude,
            longitude = location.longitude,
            courseDeg = if (location.hasBearing()) location.bearing.toDouble() else null,
            speedMps = if (location.hasSpeed()) location.speed.toDouble() else null,
            horizontalAccuracyM = if (location.hasAccuracy()) location.accuracy.toDouble() else null,
        )
        runCatching {
            eng.userLocationGeojson(fix).let { ctrl.setGeojsonSourceAsync("user_location", it) }
        }
        val mode = _uiState.value.followMode
        if (mode == FfiCameraFollowMode.FREE) return
        val cam = runCatching { ctrl.camera() }.getOrNull() ?: return
        val target = eng.computeDrivingCamera(fix, mode, viewportHeightPx, cam.zoom, cam.bearingDeg) ?: return
        val bearing = if (mode == FfiCameraFollowMode.FOLLOW_NORTH_UP) 0.0 else target.bearingDeg
        val pitch = if (mode == FfiCameraFollowMode.FOLLOW_NORTH_UP) 0.0 else target.pitchDeg
        runCatching {
            ctrl.setPadding(EdgePadding(0.0, 0.0, target.paddingBottom, 0.0))
            ctrl.flyTo(CameraPose(target.latitude, target.longitude, target.zoom, bearing, pitch), 350u)
        }
    }

    override fun onCleared() {
        locationManager?.removeUpdates(this)
        super.onCleared()
    }
}
