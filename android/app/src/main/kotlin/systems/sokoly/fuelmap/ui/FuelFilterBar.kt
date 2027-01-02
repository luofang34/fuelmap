package systems.sokoly.fuelmap.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Tune
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import uniffi.fuelmap_ffi.FfiFuelDescriptor
import uniffi.fuelmap_ffi.FfiFuelType

/**
 * Thin Material 3 fuel filter bar reading canonical labels and RGB colors directly from Rust
 * (`engine.fuelDescriptors()`).
 */
@Composable
fun FuelFilterBar(
    descriptors: List<FfiFuelDescriptor>,
    selectedFuels: Set<FfiFuelType>,
    publicOnly: Boolean,
    open24hOnly: Boolean,
    onToggleFuel: (FfiFuelType) -> Unit,
    onTogglePublic: () -> Unit,
    onToggle24h: () -> Unit,
    onOpenBlend: () -> Unit,
    modifier: Modifier = Modifier,
) {
    Row(
        modifier = modifier.horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        descriptors.forEach { desc ->
            val selected = desc.fuel in selectedFuels
            val dotColor = Color(desc.colorR.toInt(), desc.colorG.toInt(), desc.colorB.toInt())
            FilterChip(
                selected = selected,
                onClick = { onToggleFuel(desc.fuel) },
                leadingIcon = {
                    Box(
                        modifier = Modifier
                            .size(8.dp)
                            .clip(CircleShape)
                            .background(dotColor.copy(alpha = if (selected) 1f else 0.35f)),
                    )
                },
                label = { Text(desc.shortLabel, style = MaterialTheme.typography.labelMedium) },
            )
        }
        FilterChip(
            selected = publicOnly,
            onClick = onTogglePublic,
            label = { Text("Public", style = MaterialTheme.typography.labelMedium) },
        )
        FilterChip(
            selected = open24hOnly,
            onClick = onToggle24h,
            label = { Text("24h", style = MaterialTheme.typography.labelMedium) },
        )
        FilterChip(
            selected = false,
            onClick = onOpenBlend,
            leadingIcon = {
                Icon(
                    imageVector = Icons.Rounded.Tune,
                    contentDescription = "Ethanol blend calculator",
                    modifier = Modifier.size(16.dp),
                )
            },
            label = { Text("Mix", style = MaterialTheme.typography.labelMedium) },
            modifier = Modifier.padding(end = 4.dp),
        )
    }
}
