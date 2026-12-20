import Foundation

/// Offline-first conditional updater fetching `manifest.json` + `stations.sqlite.zst` from GitHub Pages.
public actor SnapshotSyncClient {
    public static let defaultBaseURL = URL(string: "https://luofang34.github.io/fuelmap/")!

    private let baseURL: URL
    private let session: URLSession
    private var cachedETag: String?

    public init(baseURL: URL = SnapshotSyncClient.defaultBaseURL, session: URLSession = .shared) {
        self.baseURL = baseURL
        self.session = session
    }

    /// Checks `manifest.json` using `If-None-Match`; when updated, downloads `stations.sqlite.zst`
    /// and asks Rust (`FuelMapEngine`) to verify SHA-256, validate SQLite, and atomically swap.
    @discardableResult
    public func refreshIfNeeded(
        engine: FuelMapEngine,
        targetSQLiteURL: URL
    ) async throws -> FfiManifest? {
        let manifestURL = baseURL.appendingPathComponent("manifest.json")
        var req = URLRequest(url: manifestURL)
        if let etag = cachedETag {
            req.setValue(etag, forHTTPHeaderField: "If-None-Match")
        }

        let (manifestData, response) = try await session.data(for: req)
        guard let http = response as? HTTPURLResponse else {
            return nil
        }
        if http.statusCode == 304 {
            return nil
        }
        guard http.statusCode == 200,
              let manifestJSON = String(data: manifestData, encoding: .utf8)
        else {
            throw URLError(.badServerResponse)
        }
        let manifestObj = try JSONDecoder().decode(RemoteManifestRef.self, from: manifestData)
        let archiveURL = baseURL.appendingPathComponent(manifestObj.data_url)
        let (archiveData, archiveResp) = try await session.data(from: archiveURL)
        guard let archiveHTTP = archiveResp as? HTTPURLResponse, archiveHTTP.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }

        let installed = try engine.installCompressedSnapshot(
            compressedZst: [UInt8](archiveData),
            manifestJson: manifestJSON,
            targetSqlitePath: targetSQLiteURL.path
        )
        if let newETag = http.value(forHTTPHeaderField: "ETag") {
            cachedETag = newETag
        }
        return installed
    }
}

private struct RemoteManifestRef: Decodable {
    let data_url: String
}
