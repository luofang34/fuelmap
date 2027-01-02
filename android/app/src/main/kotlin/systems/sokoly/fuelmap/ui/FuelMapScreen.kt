package systems.sokoly.fuelmap.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.dp
import org.maplibre_rs.mobile.MapLibreView
import systems.sokoly.fuelmap.FuelMapUiState
import systems.sokoly.fuelmap.FuelMapViewModel
import systems.sokoly.fuelmap.InspectorSheet

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FuelMapScreen(
    viewModel: FuelMapViewModel,
    layout: FuelMapLayoutSpec,
) {
    val isDark = isSystemInDarkTheme()
    val state by viewModel.uiState.collectAsState()
    var searchExpanded by remember { mutableStateOf(false) }

    LaunchedEffect(isDark) {
        viewModel.bootstrap(isDark)
    }

    val hasDetailContent = state.selectedStation != null || state.activeSheet != InspectorSheet.None

    when {
        // Galaxy Z Fold 6 half-folded Tabletop (map upper pane, inspector lower pane avoiding hinge)
        layout.isTabletopSplit && hasDetailContent -> Column(Modifier.fillMaxSize()) {
            MapHostBox(viewModel, state, layout, searchExpanded, { searchExpanded = it }, Modifier.weight(1f).fillMaxWidth())
            Spacer(Modifier.height(layout.hingeSizeDp))
            InspectorContent(viewModel, state, Modifier.weight(1f).fillMaxWidth().windowInsetsPadding(WindowInsets.safeDrawing))
        }

        // Galaxy Z Fold 6 half-folded Book (map start pane, inspector end pane avoiding hinge)
        layout.isBookSplit && hasDetailContent -> Row(Modifier.fillMaxSize()) {
            MapHostBox(viewModel, state, layout, searchExpanded, { searchExpanded = it }, Modifier.weight(1f).fillMaxHeight())
            Spacer(Modifier.width(layout.hingeSizeDp))
            InspectorContent(viewModel, state, Modifier.weight(1f).fillMaxHeight().windowInsetsPadding(WindowInsets.safeDrawing))
        }

        // Pixel Tablet / Galaxy Z Fold 6 flat unfolded: docked floating inspector card
        else -> {
            Box(Modifier.fillMaxSize()) {
                MapHostBox(viewModel, state, layout, searchExpanded, { searchExpanded = it }, Modifier.fillMaxSize())

                if (layout.inspectorWidth != null && hasDetailContent) {
                    ElevatedCard(
                        shape = RoundedCornerShape(24.dp),
                        modifier = Modifier
                            .align(Alignment.BottomEnd)
                            .windowInsetsPadding(WindowInsets.safeDrawing)
                            .padding(layout.edgeInset)
                            .width(layout.inspectorWidth),
                    ) {
                        InspectorContent(viewModel, state, Modifier.fillMaxWidth())
                    }
                }
            }

            // Cover / Tall Xperia 1 IV / Compact Phone: native Material 3 modal bottom sheet
            if (layout.inspectorWidth == null && hasDetailContent) {
                ModalBottomSheet(onDismissRequest = { viewModel.clearSelection() }) {
                    InspectorContent(viewModel, state, Modifier.fillMaxWidth())
                }
            }
        }
    }
}

@Composable
private fun MapHostBox(
    viewModel: FuelMapViewModel,
    state: FuelMapUiState,
    layout: FuelMapLayoutSpec,
    searchExpanded: Boolean,
    onSearchExpandedChange: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
) {
    val controller = viewModel.mapController
    val engine = viewModel.engine
    Box(modifier = modifier.onSizeChanged { viewModel.updateViewportHeight(it.height.toDouble()) }) {
        if (state.isReady && controller != null) {
            MapLibreView(
                controller = controller,
                modifier = Modifier.fillMaxSize(),
                gestureBridge = viewModel.gestureBridge,
                onTapFeatures = { viewModel.handleFeatureTap(it) },
                onTapBlankMap = {
                    onSearchExpandedChange(false)
                    viewModel.clearSelection()
                },
                onUserInteraction = {
                    onSearchExpandedChange(false)
                    viewModel.onUserInteraction()
                },
                onCameraChanged = { viewModel.onCameraChanged(it) },
                onNorthLockChanged = { viewModel.onNorthLockChanged(it) },
            )
        } else {
            Column(
                modifier = Modifier.align(Alignment.Center),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                CircularProgressIndicator()
                Text("Preparing offline station catalog and globe map…")
            }
        }

        // Top chrome bar: Search + Rust-driven Fuel Filter chips
        Row(
            modifier = Modifier
                .align(Alignment.TopStart)
                .fillMaxWidth()
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(horizontal = layout.edgeInset, vertical = 12.dp),
            horizontalArrangement = Arrangement.spacedBy(10.dp),
            verticalAlignment = if (searchExpanded) Alignment.Top else Alignment.CenterVertically,
        ) {
            val searchMod = if (layout.isCompactSearch && searchExpanded) {
                Modifier.weight(1f)
            } else if (layout.isCompactSearch) {
                Modifier
            } else {
                Modifier.width(layout.searchMaxWidth)
            }
            FuelMapSearchBar(
                engine = engine,
                baseFilter = viewModel.currentFilter(),
                isCompact = layout.isCompactSearch,
                isExpanded = searchExpanded || !layout.isCompactSearch,
                controlSize = layout.controlSize,
                onExpandedChange = onSearchExpandedChange,
                onSelectStation = { viewModel.focusStation(it) },
                modifier = searchMod,
            )

            if (!(layout.isCompactSearch && searchExpanded)) {
                FuelFilterBar(
                    descriptors = state.fuelDescriptors,
                    selectedFuels = state.selectedFuels,
                    publicOnly = state.publicOnly,
                    open24hOnly = state.open24hOnly,
                    onToggleFuel = { viewModel.toggleFuel(it) },
                    onTogglePublic = { viewModel.togglePublicOnly() },
                    onToggle24h = { viewModel.toggleOpen24h() },
                    onOpenBlend = { viewModel.openSheet(InspectorSheet.Blend) },
                    modifier = Modifier.weight(1f),
                )
            }
        }

        // Floating controls cluster aligned beneath top bar
        FuelMapControlsCluster(
            controller = controller,
            bearingDeg = state.bearingDeg,
            pitchDeg = state.pitchDeg,
            isNorthLocked = state.isNorthLocked,
            followMode = state.followMode,
            projection = state.projection,
            enable3DTerrain = state.enable3DTerrain,
            offlineMode = state.offlineMode,
            isLayersOpen = state.isLayersOpen,
            controlSize = layout.controlSize,
            onToggleLayers = { viewModel.setLayersOpen(!state.isLayersOpen) },
            onCycleFollow = { viewModel.cycleFollowMode() },
            onResetNorth = { viewModel.resetToNorth() },
            onFlatten2D = { viewModel.gestureBridge.animatePitch(0.0, 0.28) },
            onProjectionChange = { viewModel.setProjection(it) },
            onToggle3DTerrain = { viewModel.set3DTerrain(it) },
            onToggleOfflineMode = { viewModel.setOfflineMode(it) },
            onOpenOfflinePacks = { viewModel.openSheet(InspectorSheet.Offline) },
            onOpenBlend = { viewModel.openSheet(InspectorSheet.Blend) },
            modifier = Modifier
                .align(Alignment.TopEnd)
                .windowInsetsPadding(WindowInsets.safeDrawing)
                .padding(top = layout.controlSize + 20.dp, end = layout.edgeInset),
        )
    }
}

@Composable
private fun InspectorContent(
    viewModel: FuelMapViewModel,
    state: FuelMapUiState,
    modifier: Modifier = Modifier,
) {
    val engine = viewModel.engine ?: return
    val station = state.selectedStation
    when {
        station != null -> StationDetailPane(
            station = station,
            engine = engine,
            onClose = { viewModel.clearSelection() },
            modifier = modifier,
        )

        state.activeSheet == InspectorSheet.Blend -> BlendCalculatorPane(
            engine = engine,
            onClose = { viewModel.clearSelection() },
            modifier = modifier,
        )

        state.activeSheet == InspectorSheet.Offline -> OfflinePacksPane(
            offlineMode = state.offlineMode,
            enable3DTerrain = state.enable3DTerrain,
            installedPacks = state.installedPacks,
            availablePacks = state.availablePacks,
            busyPackId = state.busyPackId,
            errorMessage = state.packError,
            onToggleOffline = { viewModel.setOfflineMode(it) },
            onToggle3D = { viewModel.set3DTerrain(it) },
            onDownload = { viewModel.downloadPack(it) },
            onRemove = { viewModel.removePack(it) },
            onClose = { viewModel.clearSelection() },
            modifier = modifier,
        )
    }
}
