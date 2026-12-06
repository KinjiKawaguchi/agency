import Foundation

/// Why this device cannot sign a decision: it has no key, or the stored key cannot be used now. `message` is the app's own sentence for it, which is said as it is; the desk and the
/// priority row say it alike.
public struct CannotSignError: Error, LocalizedError, Equatable, Sendable {
    public let message: String

    public init(message: String) { self.message = message }

    public var errorDescription: String? { message }
}
