import AuthgateKit
import CryptoKit
import Foundation
import Testing
@testable import FuelMapAuth
@testable import FuelMapKit

struct FuelMapKitTests {
    @Test("FuelMapEngine handles Globe style, offline topo packs, nav links, blend math, driving camera, and user data")
    func engineCoreFlows() throws {
        let tmpDir = FileManager.default.temporaryDirectory
            .appendingPathComponent("fuelmap-swift-test-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: tmpDir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: tmpDir) }

        let userDB = tmpDir.appendingPathComponent("user.sqlite")
        let packsDir = tmpDir.appendingPathComponent("packs")
        let engine = try FuelMapEngine(catalogPath: nil, userDbPath: userDB.path)

        var pmtiles = Data(count: 160)
        pmtiles.replaceSubrange(0..<7, with: Data("PMTiles".utf8))
        pmtiles[7] = 3
        let sha = SHA256.hash(data: pmtiles).map { String(format: "%02x", $0) }.joined()
        let descObj: [String: Any] = [
            "id": "co-topo",
            "name": "Colorado Topo",
            "kind": "regional_topo_dem",
            "region_code": "us-co",
            "min_zoom": 0,
            "max_zoom": 8,
            "sha256": sha,
            "byte_size": pmtiles.count,
            "download_url": "co-topo.pmtiles",
            "attribution": "© Mapterhorn",
        ]
        let descJSON = String(decoding: try JSONSerialization.data(withJSONObject: descObj), as: UTF8.self)
        let installed = try engine.installOfflinePack(bytes: pmtiles, descriptorJson: descJSON, packsDir: packsDir.path)
        #expect(installed.id == "co-topo")
        #expect(try engine.listOfflinePacks().count == 1)

        let offlineCfg = try engine.resolveStyleConfig(
            theme: .dark,
            projection: .globe,
            onlineAvailable: false,
            enable3dTerrain: true
        )
        #expect(offlineCfg.basemap == .none)
        let styleJSON = engine.buildStyleJsonV2(config: offlineCfg)
        #expect(styleJSON.contains("\"globe\""))
        #expect(styleJSON.contains("pmtiles://file://"))
        #expect(!styleJSON.contains("https://"))

        #expect(try engine.removeOfflinePack(packId: "co-topo") == true)
        #expect(try engine.listOfflinePacks().isEmpty)

        let target = FfiNavTarget(latitude: 39.7392, longitude: -104.9903, label: "E85 & Go", address: nil)
        let links = try engine.buildNavigationLinks(target: target)
        #expect(links.count == 3)
        try engine.setPreferredNavApp(app: .waze)
        #expect(try engine.preferredNavApp() == .waze)

        let plan = try engine.calculateEthanolBlend(
            input: FfiBlendInput(
                tankGallons: 16.0,
                currentGallons: 4.0,
                currentEPct: 10.0,
                targetEPct: 50.0,
                e85PumpEPct: 85.0,
                baseGasEPct: 10.0
            )
        )
        #expect(abs(plan.achievedEPct - 50.0) < 1e-6)

        let fix = FfiLocationFix(
            latitude: 39.7392,
            longitude: -104.9903,
            courseDeg: 90.0,
            speedMps: 26.0,
            horizontalAccuracyM: 5.0
        )
        let cam = engine.computeDrivingCamera(
            fix: fix,
            mode: .drivingCourseUp,
            viewportHeightPx: 844.0,
            fallbackZoom: 14.0,
            fallbackBearingDeg: 0.0
        )
        #expect(cam != nil)
        #expect(cam?.bearingDeg == 90.0)
        #expect((cam?.paddingBottom ?? 0.0) > 250.0)

        #expect(try engine.toggleFavorite(stationId: "afdc:1") == true)
        let note = try engine.setStationNote(stationId: "afdc:1", note: "Pump 2", testedEPct: 77)
        #expect(note.testedEPct == 77)
    }

    @Test("PasskeyAccountSession attaches Bearer token from OidcSession store")
    func passkeySessionAuthorization() async throws {
        let env = PasskeyAuthEnvironment.staging
        #expect(env.oidcSettings.clientId == "fuelmap-ios")
        let store = InMemoryTokenStore(
            snapshot: OidcTokenSnapshot(
                accessToken: "test-jwt-token",
                accessTokenExpiry: Date().addingTimeInterval(3600),
                refreshToken: "test-refresh",
                idToken: nil
            )
        )
        let session = PasskeyAccountSession(environment: env, store: store)
        let req = try await session.authorizedRequest(for: env.syncBaseURL)
        #expect(req.value(forHTTPHeaderField: "Authorization") == "Bearer test-jwt-token")
    }

    @Test("A 401 soon after sign-in does not send the refresh token before the server takes it")
    func keepsAccessTokenUntilRefreshIsValid() async throws {
        // Nothing answers at this address, so a refresh fails the test.
        let env = PasskeyAuthEnvironment(
            issuer: try #require(URL(string: "https://auth.example.test/auth/v1/")),
            relyingPartyId: "auth.example.test",
            clientId: "fuelmap-ios",
            redirectURI: try #require(URL(string: "fuelmap://oauth/callback")),
            syncBaseURL: try #require(URL(string: "https://api.example.test")),
            submitBaseURL: try #require(URL(string: "https://api.example.test"))
        )
        // As Rauthy issues it: valid 420 s after the access token. An earlier use ends the session there.
        let issued = Int(Date().timeIntervalSince1970)
        let claims = Data(#"{"iat":\#(issued),"nbf":\#(issued + 420)}"#.utf8).base64EncodedString()
            .replacingOccurrences(of: "=", with: "")
        let store = InMemoryTokenStore(
            snapshot: OidcTokenSnapshot(
                accessToken: "fresh",
                accessTokenExpiry: Date().addingTimeInterval(600),
                refreshToken: "e30.\(claims).c2ln",
                idToken: nil,
                receivedAt: Date()
            )
        )
        let session = PasskeyAccountSession(environment: env, store: store)
        await session.invalidateAccessToken()
        let req = try await session.authorizedRequest(for: env.syncBaseURL)
        #expect(req.value(forHTTPHeaderField: "Authorization") == "Bearer fresh")
    }
}

private final class InMemoryTokenStore: OidcRefreshTokenStore, OidcTokenSnapshotStore, @unchecked Sendable {
    private let lock = NSLock()
    private var token: String?
    private var snapshot: OidcTokenSnapshot?

    init(snapshot: OidcTokenSnapshot?) {
        self.snapshot = snapshot
        self.token = snapshot?.refreshToken
    }

    func load() -> String? {
        lock.withLock { token }
    }

    func save(_ token: String?) {
        lock.withLock { self.token = token }
    }

    func loadSnapshot() -> OidcTokenSnapshot? {
        lock.withLock { snapshot }
    }

    func saveSnapshot(_ snapshot: OidcTokenSnapshot?) {
        lock.withLock {
            self.snapshot = snapshot
            self.token = snapshot?.refreshToken
        }
    }
}
