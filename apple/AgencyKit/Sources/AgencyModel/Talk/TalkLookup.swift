import AgencyAPI
import AgencyProtocol
import Foundation

extension TalkStore {
    /// The agent a conversation is with, as the list the node gave names it: the team and the `talkWith`. `nil` when the list no longer holds it, so
    /// that a screen opened for one that went away says so and never opens another agent's conversation.
    public func agent(org: String, team: String, talkWith: String) -> TalkableAgent? {
        agents.first { $0.org == org && $0.team == team && $0.talkWith == talkWith }
    }
}

extension PendingMessage {
    /// "Send again" is offered for a message that has been tried and did not get through, whether it will be tried again by itself or not: the same signed
    /// message, now. A message not tried yet is being sent.
    public var canSendAgain: Bool { failure != nil }

    /// "Discard" is offered only for a message the node refused for good: one that waits to be sent, or is being sent, may be taken by the node any
    /// moment.
    public var canDiscard: Bool { isFinallyRefused }
}

extension TalkAccess {
    /// Whether the owner may write to `agent` from this phone: without a key (`nil` custody) nothing is signed, and otherwise the team's node decides by the
    /// custody of the key.
    public static func resolve(_ agent: TalkableAgent, deviceCustody: Custody?) -> TalkAccess {
        deviceCustody.map { TalkAccess(agent, deviceCustody: $0) } ?? .noKey
    }
}
