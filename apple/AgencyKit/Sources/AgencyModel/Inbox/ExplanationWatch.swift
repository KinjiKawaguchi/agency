import AgencyAPI
import Foundation

/// What the owner has been shown of a request's explanation, so that a change is shown before they decide. The runtime may replace an explanation while a request is open, and
/// the signature does not cover what the owner read: a client that is given a changed one shows the change before it signs (`docs/protocol.md`, "Rich requests"). The
/// explanation shown when the request was opened, or when the owner last said they had read the new one, is the one decisions are made on; while the current one is not that one,
/// deciding is held, and the first decision after the owner has read the new one is confirmed whatever the setting of the confirmation says.
public struct ExplanationWatch: Equatable, Sendable {
    private var seen: Explanation?
    /// The owner has read a changed explanation: the next decision is confirmed, even when the confirmation is turned off.
    public private(set) var isConfirmationForced = false

    /// - Parameter explanation: the request's explanation as it is when the owner opens it (`nil` when it has none).
    public init(seeing explanation: Explanation?) {
        seen = explanation
    }

    /// Whether the explanation is not the one the owner was shown: it was rewritten, or one appeared or went. The change is shown, and deciding waits for the owner to say they read it.
    public func isHeld(now explanation: Explanation?) -> Bool {
        seen != explanation
    }

    /// "読みました": the explanation now is the one decisions are made on, and the next decision is confirmed.
    public mutating func acknowledge(now explanation: Explanation?) {
        guard seen != explanation else { return }
        seen = explanation
        isConfirmationForced = true
    }

    /// The confirmation was shown: what is left of the setting is what the owner chose.
    public mutating func confirmationShown() {
        isConfirmationForced = false
    }
}
