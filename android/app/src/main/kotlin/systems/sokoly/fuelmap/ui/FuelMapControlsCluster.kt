package systems.sokoly.fuelmap.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Layers
import androidx.compose.material.icons.rounded.MyLocation
import androidx.compose.material.icons.rounded.Navigation
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import uniffi.fuelmap_ffi.FfiCameraFollowMode
import uniffi.fuelmap_ffi.FfiMapProjection
import uniffi.maplibre_mobile.MapController

/**
 * Floating Material 3 control cluster mirroring iOS's calm vertical pill + dynamic `2D` button +
 * rotating CompassRose. Heading labels and rotation thresholds come directly from Rust.
 */
@Composable
fun FuelMapControlsCluster(
    controller: MapController?,
    bearingDeg: Double,
    pitchDeg: Double,
    isNorthLocked: Boolean,
    followMode: FfiCameraFollowMode,
    projection: FfiMapProjection,
    enable3DTerrain: Boolean,
    offlineMode: Boolean,
    isLayersOpen: Boolean,
    controlSize: Dp,
    onToggleLayers: () -> Unit,
    onCycleFollow: () -> Unit,
    onResetNorth: () -> Unit,
    onFlatten2D: () -> Unit,
    onProjectionChange: (FfiMapProjection) -> Unit,
    onToggle3DTerrain: (Boolean) -> Unit,
    onToggleOfflineMode: (Boolean) -> Unit,
    onOpenOfflinePacks: () -> Unit,
    onOpenBlend: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val heading = controller?.compassHeading(bearingDeg)
    val show2D = pitchDeg >= 12.0
    val showCompass = (heading?.isRotated == true) || !isNorthLocked || followMode != FfiCameraFollowMode.FREE

    Row(
        modifier = modifier,
        verticalAlignment = Alignment.Top,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        AnimatedVisibility(visible = isLayersOpen) {
            ElevatedCard(
                shape = RoundedCornerShape(20.dp),
                modifier = Modifier.width(248.dp),
            ) {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text("Projection", style = MaterialTheme.typography.titleSmall)
                    SingleChoiceSegmentedButtonRow {
                        SegmentedButton(
                            selected = projection != FfiMapProjection.MERCATOR,
                            onClick = { onProjectionChange(FfiMapProjection.VERTICAL_PERSPECTIVE) },
                            shape = SegmentedButtonDefaults.itemShape(0, 2),
                            label = { Text("Globe") },
                        )
                        SegmentedButton(
                            selected = projection == FfiMapProjection.MERCATOR,
                            onClick = { onProjectionChange(FfiMapProjection.MERCATOR) },
                            shape = SegmentedButtonDefaults.itemShape(1, 2),
                            label = { Text("Flat") },
                        )
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("3D Terrain", modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                        Switch(checked = enable3DTerrain, onCheckedChange = onToggle3DTerrain)
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text("Offline Only", modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
                        Switch(checked = offlineMode, onCheckedChange = onToggleOfflineMode)
                    }
                    HorizontalDivider()
                    TextButton(onClick = onOpenOfflinePacks) { Text("Offline Topo Packs") }
                    TextButton(onClick = onOpenBlend) { Text("Ethanol Blend Calculator") }
                }
            }
        }

        Column(
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Surface(
                shape = RoundedCornerShape(controlSize / 2),
                tonalElevation = 4.dp,
                shadowElevation = 4.dp,
            ) {
                Column(
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(6.dp),
                    modifier = Modifier.padding(vertical = 4.dp),
                ) {
                    IconButton(onClick = onToggleLayers, modifier = Modifier.size(controlSize)) {
                        Icon(
                            imageVector = if (isLayersOpen) Icons.Rounded.Close else Icons.Rounded.Layers,
                            contentDescription = "Map layers",
                            tint = if (isLayersOpen) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurface,
                        )
                    }
                    IconButton(onClick = onCycleFollow, modifier = Modifier.size(controlSize)) {
                        val icon = when (followMode) {
                            FfiCameraFollowMode.DRIVING_COURSE_UP -> Icons.Rounded.Navigation
                            else -> Icons.Rounded.MyLocation
                        }
                        Icon(
                            imageVector = icon,
                            contentDescription = "Location follow mode",
                            tint = if (followMode == FfiCameraFollowMode.FREE) {
                                MaterialTheme.colorScheme.onSurface
                            } else {
                                MaterialTheme.colorScheme.primary
                            },
                        )
                    }
                }
            }

            if (show2D) {
                Surface(
                    onClick = onFlatten2D,
                    shape = CircleShape,
                    tonalElevation = 4.dp,
                    shadowElevation = 4.dp,
                    modifier = Modifier.size(controlSize),
                ) {
                    Column(
                        verticalArrangement = Arrangement.Center,
                        horizontalAlignment = Alignment.CenterHorizontally,
                    ) {
                        Text("2D", style = MaterialTheme.typography.titleSmall, maxLines = 1)
                    }
                }
            }

            if (showCompass) {
                val spoken = heading?.spoken ?: "north"
                Surface(
                    onClick = onResetNorth,
                    shape = CircleShape,
                    tonalElevation = 4.dp,
                    shadowElevation = 4.dp,
                    modifier = Modifier
                        .size(controlSize)
                        .semantics { contentDescription = "Facing $spoken, reset north" },
                ) {
                    CompassNeedle(bearingDeg = bearingDeg, modifier = Modifier.padding(8.dp))
                }
            }
        }
    }
}

@Composable
private fun CompassNeedle(bearingDeg: Double, modifier: Modifier = Modifier) {
    val onSurface = MaterialTheme.colorScheme.onSurface
    Canvas(modifier = modifier) {
        val c = Offset(size.width / 2f, size.height / 2f)
        val r = minOf(size.width, size.height) * 0.45f
        rotate(degrees = -bearingDeg.toFloat(), pivot = c) {
            val north = Path().apply {
                moveTo(c.x, c.y - r)
                lineTo(c.x - r * 0.30f, c.y)
                lineTo(c.x + r * 0.30f, c.y)
                close()
            }
            val south = Path().apply {
                moveTo(c.x, c.y + r)
                lineTo(c.x - r * 0.30f, c.y)
                lineTo(c.x + r * 0.30f, c.y)
                close()
            }
            drawPath(north, Color(0xFFDC2626))
            drawPath(south, onSurface.copy(alpha = 0.45f))
        }
        drawCircle(color = onSurface.copy(alpha = 0.25f), radius = r * 0.14f, center = c)
    }
}
