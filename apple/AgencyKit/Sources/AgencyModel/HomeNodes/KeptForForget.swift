import Foundation

/// What forgetting a home node throws away of the decisions kept on this device for its host: the ones the node has not confirmed taking, which this app will
/// not send once the file is gone. A decision the node has refused for good is not one of them (it can no longer be sent), and one the node has taken is not
/// kept at all.
public enum KeptForForget: Equatable, Sendable {
    /// Nothing waits, or forgetting deletes nothing (another node on this device has the same host).
    case none
    /// This many decisions wait: still to be sent, being sent now, or sent with an answer that never came, so that the node may or may not have them.
    case waiting(Int)
    /// The file of kept decisions cannot be read now, which is not the same as none.
    case unreadable

    /// Reads what is kept. A read that throws is `unreadable`, never `none`.
    public init(reading load: () throws -> [PendingDecision]) {
        do {
            let count = try load().filter { !$0.isFinallyRefused }.count
            self = count == 0 ? .none : .waiting(count)
        } catch {
            self = .unreadable
        }
    }

    /// Whether the confirmation has to say something of the kept decisions.
    public var isToWarn: Bool { self != .none }
}
