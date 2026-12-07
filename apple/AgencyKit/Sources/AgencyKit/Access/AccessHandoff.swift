import Foundation

/// Why the token a sign-in redeemed cannot be used.
public enum AccessHandoffError: Error, Equatable, Sendable {
    /// The token is not a JWT with an `exp` claim.
    case malformedToken
    case expired
}

/// The token a sign-in redeemed (`SignInExchange`): what the app needs to know of it, which is when to stop using it.
public enum AccessHandoff {
    static let maxTokenLength = 8192

    /// The token a sign-in redeemed, for `host`: a JWT with an `exp` claim that has not passed. The signature is not checked
    /// (the node does that on every request); the app only needs to know when to stop using the token.
    public static func token(fromJWT jwt: String, host: String, now: Date) throws -> AccessToken {
        let expires = try expiry(ofToken: jwt)
        guard expires > now else { throw AccessHandoffError.expired }
        return AccessToken(value: jwt, host: host, expires: expires)
    }

    private static func expiry(ofToken token: String) throws -> Date {
        let segments = token.split(separator: ".", omittingEmptySubsequences: false)
        guard token.count <= maxTokenLength, segments.count == 3,
              segments.allSatisfy({ !$0.isEmpty && Base64URL.isAlphabet($0) }),
              let payload = Base64URL.decode(String(segments[1])),
              let claims = try? JSONDecoder().decode(Claims.self, from: payload)
        else { throw AccessHandoffError.malformedToken }
        return Date(timeIntervalSince1970: claims.exp)
    }

    private struct Claims: Decodable {
        let exp: Double
    }
}

/// Unpadded base64 with `-` and `_`, as the node writes the secrets of the sign-in.
public enum Base64URL {
    private static let alphabet = Set("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_".unicodeScalars)

    public static func isAlphabet(_ text: Substring) -> Bool {
        text.unicodeScalars.allSatisfy({ alphabet.contains($0) })
    }

    public static func encode(_ bytes: [UInt8]) -> String {
        Data(bytes).base64EncodedString()
            .replacingOccurrences(of: "+", with: "-")
            .replacingOccurrences(of: "/", with: "_")
            .replacingOccurrences(of: "=", with: "")
    }

    public static func decode(_ text: String) -> Data? {
        var base64 = text.replacingOccurrences(of: "-", with: "+").replacingOccurrences(of: "_", with: "/")
        base64 += String(repeating: "=", count: (4 - base64.count % 4) % 4)
        return Data(base64Encoded: base64)
    }
}
