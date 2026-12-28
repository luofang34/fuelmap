import Foundation

/// Remote catalog descriptor entry mirroring `fuelmap_core::OfflinePackDescriptor`.
public struct RemoteOfflinePackDescriptor: Decodable, Identifiable, Sendable {
    public let id: String
    public let name: String
    public let kind: String
    public let region_code: String
    public let min_zoom: UInt8
    public let max_zoom: UInt8
    public let sha256: String
    public let byte_size: UInt64
    public let download_url: String
    public let attribution: String
}

private struct RemoteOfflinePackCatalog: Decodable {
    let schema_version: UInt32
    let generated_at: String
    let packs: [RemoteOfflinePackDescriptor]
}

/// Downloads prebuilt PMTiles v3 offline topo/basemap packs and installs them via `FuelMapEngine`.
public actor OfflinePackSyncClient {
    public static let defaultBaseURL = URL(string: "https://luofang34.github.io/fuelmap/packs/")!

    private let baseURL: URL
    private let session: URLSession

    public init(
        baseURL: URL = OfflinePackSyncClient.defaultBaseURL,
        session: URLSession = .shared
    ) {
        self.baseURL = baseURL
        self.session = session
    }

    /// Fetches `offline_packs.json` from GitHub Pages or configured CDN.
    public func fetchCatalog() async throws -> [RemoteOfflinePackDescriptor] {
        let url = baseURL.appendingPathComponent("offline_packs.json")
        let (data, response) = try await session.data(from: url)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }
        return try JSONDecoder().decode(RemoteOfflinePackCatalog.self, from: data).packs
    }

    /// Downloads `descriptor` and atomically installs it into `packsDir` with SHA-256 and
    /// PMTiles v3 verification inside Rust (`FuelMapEngine`).
    public func downloadAndInstall(
        descriptor: RemoteOfflinePackDescriptor,
        engine: FuelMapEngine,
        packsDir: URL
    ) async throws -> FfiInstalledOfflinePack {
        let archiveURL: URL
        if let absolute = URL(string: descriptor.download_url), absolute.scheme != nil {
            archiveURL = absolute
        } else {
            archiveURL = baseURL.appendingPathComponent(descriptor.download_url)
        }
        let (data, response) = try await session.data(from: archiveURL)
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else {
            throw URLError(.badServerResponse)
        }
        let descriptorData = try encodeDescriptor(descriptor)
        guard let descriptorJSON = String(data: descriptorData, encoding: .utf8) else {
            throw URLError(.cannotDecodeContentData)
        }
        return try engine.installOfflinePack(
            bytes: data,
            descriptorJson: descriptorJSON,
            packsDir: packsDir.path
        )
    }

    private func encodeDescriptor(_ d: RemoteOfflinePackDescriptor) throws -> Data {
        let obj: [String: Any] = [
            "id": d.id,
            "name": d.name,
            "kind": d.kind,
            "region_code": d.region_code,
            "min_zoom": d.min_zoom,
            "max_zoom": d.max_zoom,
            "sha256": d.sha256,
            "byte_size": d.byte_size,
            "download_url": d.download_url,
            "attribution": d.attribution,
        ]
        return try JSONSerialization.data(withJSONObject: obj)
    }
}
