import Foundation

/// How a recent decision is opened in the inbox: by a key that no request's key starts with (`<org>:<team>:<request>`), so that one selection holds either (the web's `decided:`).
public enum DecidedKey {
    private static let prefix = "decided:"

    public static func key(of decisionID: String) -> String { prefix + decisionID }

    /// The decision a key opens, or `nil` for the key of a request.
    public static func decisionID(in key: String) -> String? {
        key.hasPrefix(prefix) ? String(key.dropFirst(prefix.count)) : nil
    }

    public static func isKey(_ key: String) -> Bool { decisionID(in: key) != nil }
}
