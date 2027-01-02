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
import androidx.compose.material.icons.rounded.Navigation
import androidx.compose.material.icons.rounded.Star
import androidx.compose.material.icons.rounded.StarOutline
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import systems.sokoly.fuelmap.NavigationLauncher
import uniffi.fuelmap_ffi.FfiNavApp
import uniffi.fuelmap_ffi.FfiStation
import uniffi.fuelmap_ffi.FuelMapEngine

@Composable
fun StationDetailPane(
    station: FfiStation,
    engine: FuelMapEngine,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    var isFavorite by remember(station.id) { mutableStateOf(false) }
    var noteText by remember(station.id) { mutableStateOf("") }
    var testedPct by remember(station.id) { mutableStateOf("") }
    val address = remember(station.id) { engine.formatStationAddress(station.id) }

    LaunchedEffect(station.id) {
        isFavorite = runCatching { engine.listFavorites().any { it.stationId == station.id } }.getOrDefault(false)
        runCatching { engine.getStationNote(station.id) }.getOrNull()?.let { saved ->
            noteText = saved.note
            testedPct = saved.testedEPct?.toString().orEmpty()
        }
    }

    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
            Text(station.name, style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            IconButton(onClick = { isFavorite = runCatching { engine.toggleFavorite(station.id) }.getOrDefault(isFavorite) }) {
                Icon(
                    imageVector = if (isFavorite) Icons.Rounded.Star else Icons.Rounded.StarOutline,
                    contentDescription = "Favorite",
                )
            }
            IconButton(onClick = onClose) {
                Icon(Icons.Rounded.Close, contentDescription = "Close")
            }
        }
        if (address.isNotEmpty()) {
            Text(address, style = MaterialTheme.typography.bodyMedium)
        }
        station.hours?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant) }

        Button(
            onClick = { NavigationLauncher.open(context, FfiNavApp.GOOGLE_MAPS, station, engine) },
            modifier = Modifier.fillMaxWidth(),
        ) {
            Icon(Icons.Rounded.Navigation, contentDescription = null)
            Text("  Navigate with Google Maps")
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.fillMaxWidth()) {
            OutlinedButton(
                onClick = { NavigationLauncher.open(context, FfiNavApp.WAZE, station, engine) },
                modifier = Modifier.weight(1f),
            ) { Text("Waze") }
            OutlinedButton(
                onClick = { NavigationLauncher.open(context, FfiNavApp.APPLE_MAPS, station, engine) },
                modifier = Modifier.weight(1f),
            ) { Text("Web Maps") }
        }

        HorizontalDivider()
        Text("Available Fuels", style = MaterialTheme.typography.titleSmall)
        station.fuels.forEach { offer ->
            Column {
                Text(offer.fuel.name, style = MaterialTheme.typography.bodyMedium)
                if (offer.blenderPump) {
                    Text("Blender Pump", style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                offer.blendSummary?.let {
                    Text(it, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }

        HorizontalDivider()
        Text("Personal Note (Local / Optional E2EE Sync)", style = MaterialTheme.typography.titleSmall)
        OutlinedTextField(
            value = noteText,
            onValueChange = { noteText = it },
            placeholder = { Text("Pump #, access notes...") },
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = testedPct,
            onValueChange = { testedPct = it.filter(Char::isDigit) },
            placeholder = { Text("Tested E% (optional)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            onClick = {
                val parsed = testedPct.toUByteOrNull()
                runCatching { engine.setStationNote(station.id, noteText, parsed) }
            },
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("Save Note")
        }
    }
}
