import AgencyAPI
import Foundation

/// What a failed send of a kept decision comes to, and when it is tried again.
public enum SendFailure: Equatable, Sendable {
    /// The node answered 2xx but in words this app does not read: the node took it (nothing but a 2xx gets to be read).
    case taken
    /// Nothing the owner can mend: no network, a node that is busy or down, a runtime that did not answer in time. `after` is how long the
    /// node asked to wait (`Retry-After`), when it did.
    case retry(reason: String, after: TimeInterval? = nil)
    /// A refusal that sending again will not change: not the account's to decide, a bad signature, expired, malformed.
    case final(reason: String)
    /// The Access sign-in has ended: nothing is sent until it runs again, and nothing is dropped.
    case signInEnded

    public static func of(_ error: Error) -> SendFailure {
        switch error {
        case NodeError.sessionExpired, NodeError.notSignedIn:
            // The Access sign-in ended: the gate answers with a redirect, which the client reads as `sessionExpired`. A 401 from the node is
            // not this, but for the node's sentence to sign in again (below): on an envelope it says the signing device is not (or no longer) the
            // account's, which sending again will not change.
            return .signInEnded
        case NodeError.unreadable:
            return .taken
        case NodeError.http(status: 401, message: NodeClient.signInAgainMessage):
            // The node cannot check the token the app holds (its provider's key is not one it has): the same sign-in that ended, whatever the route. The client has already run
            // the sign-in and sent the envelope once more; when this still comes, the decision waits for the sign-in and is sent after it, and is never dropped.
            return .signInEnded
        case NodeError.busy(let status, let message, let wait):
            return .retry(reason: message ?? "HTTP \(status)", after: wait)
        case NodeError.http(let status, let message):
            let reason = message ?? "HTTP \(status)"
            return isTemporary(status: status) ? .retry(reason: reason) : .final(reason: reason)
        case is CancellationError:
            return .retry(reason: "")
        default:
            // A transport that did not get an answer (no network, a timeout, a lost connection): the same envelope goes again.
            return .retry(reason: error.localizedDescription)
        }
    }

    /// A status that another try may change: the request did not get to be judged (timeout, too many, the node or what is behind it
    /// busy or down).
    static func isTemporary(status: Int) -> Bool {
        NodeError.isBusy(status: status)
    }

    /// The most a node can make a kept decision wait for: an hour, as on the web.
    public static let longestWait: TimeInterval = 3600

    /// Seconds to wait after the `attempts`-th failed try: 5 s, 15 s, 1 min, 5 min, and then 5 min each time.
    public static func delay(afterAttempts attempts: Int) -> TimeInterval {
        let steps: [TimeInterval] = [5, 15, 60, 300]
        return steps[min(max(attempts, 1), steps.count) - 1]
    }

    /// Seconds to wait after the `attempts`-th failed try when the node `asked` for some: what it asked for (at most an hour) when that is
    /// longer than the backoff, else the backoff.
    public static func wait(afterAttempts attempts: Int, asked: TimeInterval?) -> TimeInterval {
        max(delay(afterAttempts: attempts), min(asked ?? 0, longestWait))
    }
}
