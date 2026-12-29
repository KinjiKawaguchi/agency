import Foundation

public enum NodeError: Error, Equatable, Sendable {
    /// There is no Access token yet, or the stored one has expired.
    case notSignedIn
    /// Access answered with a redirect to its login: the session is over and the sign-in has to run again.
    case sessionExpired
    /// The node answered with an error status. `message` is the node's own text when it sent one.
    case http(status: Int, message: String?)
    /// A write that failed in a way another try may mend (`isBusy(status:)`) and that said how long to wait (`Retry-After`, whole seconds).
    case busy(status: Int, message: String?, retryAfter: TimeInterval)
    /// The answer is not what the client API documents.
    case unreadable(String)

    /// A status that says the request did not get to be judged: a timeout, too many requests, the node or what is behind it busy or down.
    /// Another try may change it; any other 4xx is an answer.
    public static func isBusy(status: Int) -> Bool {
        status == 408 || status == 425 || status == 429 || (500...599).contains(status)
    }
}

/// A refusal whose words the app chooses by its code (`docs/protocol.md`, "Refusals"), thrown by the writes that ask for it.
public struct CodedRefusal: Error, Equatable, Sendable {
    public let status: Int
    public let code: String

    public init(status: Int, code: String) {
        self.status = status
        self.code = code
    }
}
