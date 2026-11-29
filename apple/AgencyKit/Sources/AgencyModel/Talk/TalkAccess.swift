import AgencyAPI
import AgencyProtocol
import Foundation

/// Whether a message from this device would be taken, said before anyone writes: the team's node names the key custodies it takes messages from
/// (`TalkableAgent.takesCustody`), and this device's key is kept in one.
public enum TalkAccess: Equatable, Sendable {
    case allowed
    /// The node names none: the team's setting is wrong and messages to its agents are off, whatever device writes.
    case off
    /// The node takes messages from other kinds of key than this device's.
    case notFromThisDevice
    /// This phone has no key to sign with: a conversation only reads.
    case noKey

    public init(_ agent: TalkableAgent, deviceCustody: KeyCustody) {
        if agent.takesCustody.isEmpty {
            self = .off
        } else {
            self = agent.takesCustody.contains(deviceCustody) ? .allowed : .notFromThisDevice
        }
    }

    /// What the screen says in place of the composer; `nil` when messages can be written.
    public var words: String? {
        switch self {
        case .allowed: nil
        case .off: Ja.Talk.Composer.off
        case .notFromThisDevice: Ja.Talk.Composer.notFromThisDevice
        case .noKey: Ja.Talk.Composer.noKey
        }
    }
}

extension MessageError {
    /// What a refused text is told, in words: only the problems of the words themselves are the owner's to fix on the screen.
    public var composerWords: String? {
        switch self {
        case .hiddenCharacter: Ja.Talk.Composer.hidden
        case .textTooLong: Ja.Talk.Composer.tooLong
        case .empty, .notTrimmed, .malformedID, .malformedTarget, .malformedReply, .malformedTime: nil
        }
    }
}
