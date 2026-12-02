import Foundation

/// How many of the things kept on this device for a home node's host forgetting the node throws away: the ones the node has not confirmed taking, which this
/// app will not send once the file is gone. One the node has refused for good is not one of them (it can no longer be sent), and one the node has taken is not
/// kept at all.
public enum KeptCount: Equatable, Sendable {
    /// Nothing waits, or forgetting deletes nothing (another node on this device has the same host).
    case none
    /// This many wait: still to be sent, being sent now, or sent with an answer that never came, so that the node may or may not have them.
    case waiting(Int)
    /// The file cannot be read now, which is not the same as none.
    case unreadable

    /// Reads what is kept. A read that throws is `unreadable`, never `none`.
    public init<Item: KeptItem>(reading load: () throws -> [Item]) {
        do {
            let count = try load().filter { !$0.isFinallyRefused }.count
            self = count == 0 ? .none : .waiting(count)
        } catch {
            self = .unreadable
        }
    }

    /// Whether the confirmation has to say something of what is kept.
    public var isToWarn: Bool { self != .none }
}

/// What forgetting a home node throws away of what this device kept for its host: the decisions and the messages to agents that wait for the node.
public struct KeptForForget: Equatable, Sendable {
    public let decisions: KeptCount
    public let messages: KeptCount

    public init(decisions: KeptCount, messages: KeptCount) {
        self.decisions = decisions
        self.messages = messages
    }

    /// Nothing is kept, or forgetting deletes nothing.
    public static let none = KeptForForget(decisions: .none, messages: .none)

    /// Whether the confirmation has to say something of what is kept.
    public var isToWarn: Bool { decisions.isToWarn || messages.isToWarn }
}
