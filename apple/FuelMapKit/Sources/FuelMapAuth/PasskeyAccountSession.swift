import AuthgateKit
import Foundation

/// Thin observable facade around `AuthgateKit`'s `OidcSession` for optional passkey sign-in.
/// Users never need an account to browse, filter, search, navigate, or store local favorites/notes.
public actor PasskeyAccountSession {
    public let environment: PasskeyAuthEnvironment
    private let session: OidcSession

    public init(environment: PasskeyAuthEnvironment = .staging) {
        self.environment = environment
        self.session = OidcSession(settings: environment.oidcSettings)
    }

    public func accessToken() async throws -> String {
        try await session.accessToken()
    }

    public func invalidateAccessToken() async {
        await session.invalidateAccessToken()
    }

    public func authorizedRequest(for url: URL, method: String = "GET") async throws -> URLRequest {
        var req = URLRequest(url: url)
        req.httpMethod = method
        let token = try await accessToken()
        req.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization")
        return req
    }
}
