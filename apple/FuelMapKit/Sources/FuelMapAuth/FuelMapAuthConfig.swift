import AuthgateKit
import Foundation

/// Environment-neutral OIDC and relying-party configuration for native passkey sign-in.
/// Kept free of FuelMap domain types so this module can upstream directly into `SokolySystems/authgate`.
public struct PasskeyAuthEnvironment: Sendable, Equatable {
    public let issuer: URL
    public let relyingPartyId: String
    public let clientId: String
    public let redirectURI: URL
    public let syncBaseURL: URL
    public let submitBaseURL: URL

    public init(
        issuer: URL,
        relyingPartyId: String,
        clientId: String,
        redirectURI: URL,
        syncBaseURL: URL,
        submitBaseURL: URL
    ) {
        self.issuer = issuer
        self.relyingPartyId = relyingPartyId
        self.clientId = clientId
        self.redirectURI = redirectURI
        self.syncBaseURL = syncBaseURL
        self.submitBaseURL = submitBaseURL
    }

    public static let staging = PasskeyAuthEnvironment(
        issuer: URL(string: "https://auth-staging.sokoly.systems/auth/v1/")!,
        relyingPartyId: "auth-staging.sokoly.systems",
        clientId: "fuelmap-ios",
        redirectURI: URL(string: "fuelmap://oauth/callback")!,
        syncBaseURL: URL(string: "https://api-test.sokoly.systems")!,
        submitBaseURL: URL(string: "https://api-test.sokoly.systems")!
    )

    public var oidcSettings: OidcSettings {
        OidcSettings(
            issuer: issuer,
            clientId: clientId,
            redirectURI: redirectURI,
            scopes: ["openid"]
        )
    }
}
