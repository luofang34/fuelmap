package systems.sokoly.fuelmap.kit

import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import uniffi.fuelmap_ffi.FfiManifest
import uniffi.fuelmap_ffi.FuelMapEngine

/**
 * Thin HTTP byte fetcher delegating manifest parsing, SHA-256 verification, SQLite quick_check,
 * and atomic snapshot replacement to Rust ([FuelMapEngine]).
 */
class SnapshotSyncClient(
    private val baseUrl: String,
) {
    @Volatile private var cachedETag: String? = null

    suspend fun refreshIfNeeded(
        engine: FuelMapEngine,
        targetSqliteFile: File,
    ): FfiManifest? = withContext(Dispatchers.IO) {
        val manifestConn = (URL("${baseUrl.trimEnd('/')}/manifest.json").openConnection() as HttpURLConnection).apply {
            connectTimeout = 10_000
            readTimeout = 20_000
            cachedETag?.let { setRequestProperty("If-None-Match", it) }
        }
        try {
            when (manifestConn.responseCode) {
                HttpURLConnection.HTTP_NOT_MODIFIED -> return@withContext null
                HttpURLConnection.HTTP_OK -> Unit
                else -> return@withContext null
            }
            val manifestJson = manifestConn.inputStream.bufferedReader().use { it.readText() }
            val dataPath = engine.parseManifestDataUrl(manifestJson)
            val archiveUrl = resolveUrl(baseUrl, dataPath)
            val archiveBytes = fetchBytes(archiveUrl) ?: return@withContext null
            val installed = engine.installCompressedSnapshot(
                compressedZst = archiveBytes,
                manifestJson = manifestJson,
                targetSqlitePath = targetSqliteFile.absolutePath,
            )
            manifestConn.getHeaderField("ETag")?.let { cachedETag = it }
            installed
        } finally {
            manifestConn.disconnect()
        }
    }

    private fun fetchBytes(url: String): ByteArray? {
        val conn = (URL(url).openConnection() as HttpURLConnection).apply {
            connectTimeout = 10_000
            readTimeout = 30_000
        }
        return try {
            if (conn.responseCode == HttpURLConnection.HTTP_OK) conn.inputStream.use { it.readBytes() } else null
        } finally {
            conn.disconnect()
        }
    }

    private fun resolveUrl(base: String, target: String): String =
        if (target.startsWith("http://") || target.startsWith("https://")) target else "${base.trimEnd('/')}/${target.trimStart('/')}"
}
