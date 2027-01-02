package systems.sokoly.fuelmap.kit

import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.fuelmap_ffi.FfiInstalledOfflinePack
import uniffi.fuelmap_ffi.FfiOfflinePackDescriptor
import uniffi.fuelmap_ffi.FuelMapEngine

/**
 * Thin HTTP byte fetcher delegating offline catalog parsing, PMTiles v3 validation, SHA-256
 * verification, and atomic install to Rust ([FuelMapEngine]).
 */
class OfflinePackSyncClient(
    private val baseUrl: String,
) {
    suspend fun fetchCatalog(engine: FuelMapEngine): List<FfiOfflinePackDescriptor> = withContext(Dispatchers.IO) {
        val conn = (URL("${baseUrl.trimEnd('/')}/offline_packs.json").openConnection() as HttpURLConnection).apply {
            connectTimeout = 10_000
            readTimeout = 20_000
        }
        try {
            if (conn.responseCode != HttpURLConnection.HTTP_OK) {
                throw IllegalStateException("HTTP ${conn.responseCode} fetching offline pack catalog")
            }
            val json = conn.inputStream.bufferedReader().use { it.readText() }
            engine.parseOfflinePackCatalog(json)
        } finally {
            conn.disconnect()
        }
    }

    suspend fun downloadAndInstall(
        descriptor: FfiOfflinePackDescriptor,
        engine: FuelMapEngine,
        packsDir: File,
    ): FfiInstalledOfflinePack = withContext(Dispatchers.IO) {
        val url = if (descriptor.downloadUrl.startsWith("http://") || descriptor.downloadUrl.startsWith("https://")) {
            descriptor.downloadUrl
        } else {
            "${baseUrl.trimEnd('/')}/${descriptor.downloadUrl.trimStart('/')}"
        }
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 10_000
            readTimeout = 60_000
        }
        try {
            if (conn.responseCode != HttpURLConnection.HTTP_OK) {
                throw IllegalStateException("HTTP ${conn.responseCode} downloading ${descriptor.id}")
            }
            val bytes = conn.inputStream.use { it.readBytes() }
            engine.installOfflinePackDescriptor(
                bytes = bytes,
                descriptor = descriptor,
                packsDir = packsDir.absolutePath,
            )
        } finally {
            conn.disconnect()
        }
    }
}
