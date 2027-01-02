package systems.sokoly.fuelmap.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import uniffi.fuelmap_ffi.FfiBlendInput
import uniffi.fuelmap_ffi.FuelMapEngine

@Composable
fun BlendCalculatorPane(
    engine: FuelMapEngine,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    var tankGallons by remember { mutableDoubleStateOf(16.0) }
    var currentGallons by remember { mutableDoubleStateOf(4.0) }
    var currentEPct by remember { mutableDoubleStateOf(10.0) }
    var targetEPct by remember { mutableDoubleStateOf(50.0) }
    var e85PumpPct by remember { mutableDoubleStateOf(80.0) }
    var baseGasPct by remember { mutableDoubleStateOf(10.0) }

    val plan = runCatching {
        engine.calculateEthanolBlend(
            FfiBlendInput(
                tankGallons = tankGallons,
                currentGallons = currentGallons.coerceAtMost(tankGallons),
                currentEPct = currentEPct,
                targetEPct = targetEPct,
                e85PumpEPct = e85PumpPct,
                baseGasEPct = baseGasPct,
            ),
        )
    }.getOrNull()

    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
            Text("Ethanol Blend", style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            IconButton(onClick = onClose) { Icon(Icons.Rounded.Close, contentDescription = "Close") }
        }
        SliderRow("Tank Size (gal)", tankGallons, 5.0..40.0) { tankGallons = it }
        SliderRow("Current Fill (gal)", currentGallons.coerceAtMost(tankGallons), 0.0..tankGallons) { currentGallons = it }
        SliderRow("Current E%", currentEPct, 0.0..85.0) { currentEPct = it }
        SliderRow("Target E%", targetEPct, 10.0..85.0) { targetEPct = it }
        SliderRow("E85 Pump E%", e85PumpPct, 51.0..90.0) { e85PumpPct = it }
        SliderRow("Base Gas E%", baseGasPct, 0.0..15.0) { baseGasPct = it }

        if (plan != null) {
            HorizontalDivider()
            Text("Add E85: %.2f gal".format(plan.addE85Gallons), style = MaterialTheme.typography.titleMedium)
            Text("Add Base Gas: %.2f gal".format(plan.addBaseGasGallons), style = MaterialTheme.typography.titleMedium)
            Text("Resulting Blend: E%.1f".format(plan.achievedEPct), style = MaterialTheme.typography.bodyLarge)
            if (plan.clamped) {
                Text(
                    "Target cannot be reached exactly without draining fuel first.",
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.error,
                )
            }
        }
    }
}

@Composable
private fun SliderRow(
    label: String,
    value: Double,
    range: ClosedFloatingPointRange<Double>,
    onValueChange: (Double) -> Unit,
) {
    Column {
        Row(modifier = Modifier.fillMaxWidth()) {
            Text(label, modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            Text("%.1f".format(value), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Slider(
            value = value.toFloat(),
            onValueChange = { onValueChange(it.toDouble()) },
            valueRange = range.start.toFloat()..range.endInclusive.toFloat(),
        )
    }
}
