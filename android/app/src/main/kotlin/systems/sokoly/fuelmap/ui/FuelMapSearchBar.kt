package systems.sokoly.fuelmap.ui

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Close
import androidx.compose.material.icons.rounded.LocalGasStation
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import uniffi.fuelmap_ffi.FfiStation
import uniffi.fuelmap_ffi.FfiStationFilter
import uniffi.fuelmap_ffi.FuelMapEngine

@Composable
fun FuelMapSearchBar(
    engine: FuelMapEngine?,
    baseFilter: FfiStationFilter,
    isCompact: Boolean,
    isExpanded: Boolean,
    controlSize: Dp,
    onExpandedChange: (Boolean) -> Unit,
    onSelectStation: (FfiStation) -> Unit,
    modifier: Modifier = Modifier,
) {
    var query by remember { mutableStateOf("") }
    var results by remember { mutableStateOf<List<FfiStation>>(emptyList()) }

    fun runSearch(q: String) {
        val trimmed = q.trim()
        if (engine == null || trimmed.isEmpty()) {
            results = emptyList()
            return
        }
        val f = baseFilter.copy(searchQuery = trimmed)
        results = runCatching { engine.searchStations(f, 25u) }.getOrDefault(emptyList())
    }

    Column(modifier = modifier) {
        if (isCompact && !isExpanded) {
            Surface(
                onClick = { onExpandedChange(true) },
                shape = CircleShape,
                tonalElevation = 4.dp,
                shadowElevation = 4.dp,
                modifier = Modifier.size(controlSize),
            ) {
                Icon(
                    imageVector = Icons.Rounded.Search,
                    contentDescription = "Search fuel stations",
                    modifier = Modifier.padding(11.dp),
                )
            }
        } else {
            Surface(
                shape = RoundedCornerShape(28.dp),
                tonalElevation = 4.dp,
                shadowElevation = 4.dp,
            ) {
                OutlinedTextField(
                    value = query,
                    onValueChange = {
                        query = it
                        runSearch(it)
                    },
                    placeholder = { Text("Search stations, cities, or ZIP") },
                    singleLine = true,
                    leadingIcon = { Icon(Icons.Rounded.Search, contentDescription = null) },
                    trailingIcon = {
                        if (query.isNotEmpty() || isCompact) {
                            IconButton(
                                onClick = {
                                    if (query.isNotEmpty()) {
                                        query = ""
                                        results = emptyList()
                                    } else {
                                        onExpandedChange(false)
                                    }
                                },
                            ) {
                                Icon(Icons.Rounded.Close, contentDescription = "Clear or close search")
                            }
                        }
                    },
                    shape = RoundedCornerShape(28.dp),
                    modifier = Modifier.fillMaxWidth(),
                )
            }
        }

        if (isExpanded && query.isNotBlank()) {
            ElevatedCard(
                shape = RoundedCornerShape(20.dp),
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 6.dp)
                    .heightIn(max = 320.dp),
            ) {
                if (results.isEmpty()) {
                    Text(
                        text = "No matching stations found",
                        style = MaterialTheme.typography.bodyMedium,
                        modifier = Modifier.padding(14.dp),
                    )
                } else {
                    LazyColumn {
                        items(results, key = { it.id }) { st ->
                            Row(
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable {
                                        onExpandedChange(false)
                                        onSelectStation(st)
                                    }
                                    .padding(horizontal = 14.dp, vertical = 10.dp),
                            ) {
                                Icon(
                                    imageVector = Icons.Rounded.LocalGasStation,
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.primary,
                                    modifier = Modifier.size(20.dp),
                                )
                                Spacer(Modifier.width(10.dp))
                                Column(Modifier.weight(1f)) {
                                    Text(st.name, style = MaterialTheme.typography.bodyMedium, maxLines = 1)
                                    val subtitle = engine?.formatStationSubtitle(st.id).orEmpty()
                                    if (subtitle.isNotEmpty()) {
                                        Text(
                                            subtitle,
                                            style = MaterialTheme.typography.bodySmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            maxLines = 1,
                                        )
                                    }
                                }
                                val badge = engine?.formatStationFuelsBadge(st.id).orEmpty()
                                if (badge.isNotEmpty()) {
                                    Spacer(Modifier.width(8.dp))
                                    Text(
                                        badge,
                                        style = MaterialTheme.typography.labelSmall,
                                        color = MaterialTheme.colorScheme.primary,
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
