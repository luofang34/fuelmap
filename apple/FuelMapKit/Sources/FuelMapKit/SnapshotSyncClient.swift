import Foundation

/// Thin HTTP byte fetcher delegating manifest parsing, SHA-256 verification, SQLite quick_check,
/// and atomic swap to Rust (`FuelMapEngine`).
public actor SnapshotSyncClient {
    private let baseURL: URL
    private let session: URLSession
    private var cachedETag: String?

    public init(baseURL: URL, session: URLSession = .shared) {
        self.baseURL = baseURL
        self.session = session
    }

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
        guard let http = response as? HTTPURLResponse else { return nil }
        if http.statusCode == 304 { return nil }
        guard http.statusCode == 200,
              let manifestJSON = String(data: manifestData, encoding: .utf8)
        else {
            throw URLError(.badServerResponse)
        }
        let dataPath = try engine.parseManifestDataUrl(manifestJson: manifestJSON)
        let archiveURL = baseURL.appendingPathComponent(dataPath)
        let (archiveData, archiveResp) = try await session.data(from: archiveURL)
        guard let archiveHTTP = archiveResp as? HTTPURLResponse, archiveHTTP.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }
        let installed = try engine.installCompressedSnapshot(
            compressedZst: archiveData,
            manifestJson: manifestJSON,
            targetSqlitePath: targetSQLiteURL.path
        )
        if let newETag = http.value(forHTTPHeaderField: "ETag") {
            cachedETag = newETag
        }
        return installed
    }
}
