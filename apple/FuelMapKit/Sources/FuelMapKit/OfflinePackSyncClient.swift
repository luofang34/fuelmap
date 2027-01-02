import Foundation

/// Thin HTTP byte fetcher delegating offline catalog parsing, PMTiles v3 verification, SHA-256
/// checking, and atomic installation to Rust (`FuelMapEngine`).
public actor OfflinePackSyncClient {
    private let baseURL: URL
    private let session: URLSession

    public init(baseURL: URL, session: URLSession = .shared) {
        self.baseURL = baseURL
        self.session = session
    }

    public func fetchCatalog(engine: FuelMapEngine) async throws -> [FfiOfflinePackDescriptor] {
        let url = baseURL.appendingPathComponent("offline_packs.json")
        let (data, response) = try await session.data(from: url)
        guard let http = response as? HTTPURLResponse,
              http.statusCode == 200,
              let json = String(data: data, encoding: .utf8)
        else {
            throw URLError(.badServerResponse)
        }
        return try engine.parseOfflinePackCatalog(catalogJson: json)
    }

    public func downloadAndInstall(
        descriptor: FfiOfflinePackDescriptor,
        engine: FuelMapEngine,
        packsDir: URL
    ) async throws -> FfiInstalledOfflinePack {
        let archiveURL: URL
        if let absolute = URL(string: descriptor.downloadUrl), absolute.scheme != nil {
            archiveURL = absolute
        } else {
            archiveURL = baseURL.appendingPathComponent(descriptor.downloadUrl)
        }
        let (data, response) = try await session.data(from: archiveURL)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }
        return try engine.installOfflinePackDescriptor(
            bytes: data,
            descriptor: descriptor,
            packsDir: packsDir.path
        )
    }
}
