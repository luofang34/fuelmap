package systems.sokoly.fuelmap.ui

import android.text.format.Formatter
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.CheckCircle
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.Delete
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import uniffi.fuelmap_ffi.FfiInstalledOfflinePack
import uniffi.fuelmap_ffi.FfiOfflinePackDescriptor

@Composable
fun OfflinePacksPane(
    offlineMode: Boolean,
    enable3DTerrain: Boolean,
    installedPacks: List<FfiInstalledOfflinePack>,
    availablePacks: List<FfiOfflinePackDescriptor>,
    busyPackId: String?,
    errorMessage: String?,
    onToggleOffline: (Boolean) -> Unit,
    onToggle3D: (Boolean) -> Unit,
    onDownload: (FfiOfflinePackDescriptor) -> Unit,
    onRemove: (String) -> Unit,
    onClose: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val context = LocalContext.current
    Column(
        modifier = modifier
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
            Text("Offline Topo Maps", style = MaterialTheme.typography.titleLarge, modifier = Modifier.weight(1f))
            IconButton(onClick = onClose) { Icon(Icons.Rounded.Close, contentDescription = "Close") }
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("Offline Mode (Local Packs Only)", modifier = Modifier.weight(1f))
            Switch(checked = offlineMode, onCheckedChange = onToggleOffline)
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text("3D Topo Terrain & Relief", modifier = Modifier.weight(1f))
            Switch(checked = enable3DTerrain, onCheckedChange = onToggle3D)
        }

        HorizontalDivider()
        Text("Installed Packs", style = MaterialTheme.typography.titleSmall)
        if (installedPacks.isEmpty()) {
            Text("No offline topo or basemap packs installed yet.", style = MaterialTheme.typography.bodySmall)
        } else {
            installedPacks.forEach { pack ->
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                    Column(Modifier.weight(1f)) {
                        Text(pack.name, style = MaterialTheme.typography.bodyMedium)
                        Text(
                            "z${pack.minZoom}–z${pack.maxZoom} · ${Formatter.formatShortFileSize(context, pack.byteSize.toLong())}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    IconButton(onClick = { onRemove(pack.id) }) {
                        Icon(Icons.Rounded.Delete, contentDescription = "Remove pack")
                    }
                }
            }
        }

        HorizontalDivider()
        Text("Available Regional Downloads", style = MaterialTheme.typography.titleSmall)
        if (errorMessage != null) {
            Text(errorMessage, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.error)
        }
        if (availablePacks.isEmpty()) {
            Text("No prebuilt offline packs published yet.", style = MaterialTheme.typography.bodySmall)
        } else {
            availablePacks.forEach { desc ->
                val installed = installedPacks.any { it.id == desc.id }
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.fillMaxWidth()) {
                    Column(Modifier.weight(1f)) {
                        Text(desc.name, style = MaterialTheme.typography.bodyMedium)
                        Text(
                            "z${desc.minZoom}–z${desc.maxZoom} · ${Formatter.formatShortFileSize(context, desc.byteSize.toLong())}",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    when {
                        installed -> Icon(Icons.Rounded.CheckCircle, contentDescription = "Installed", tint = MaterialTheme.colorScheme.primary)
                        busyPackId == desc.id -> CircularProgressIndicator()
                        else -> Button(onClick = { onDownload(desc) }) { Text("Download") }
                    }
                }
            }
        }
    }
}
