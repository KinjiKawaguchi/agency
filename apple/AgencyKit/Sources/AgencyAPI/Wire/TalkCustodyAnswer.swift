import Foundation

/// What the node answers to the owner's change of who may write to a team's agents (`docs/protocol.md`, "Who may write, from the owner's client"): `202` while the root's key has
/// not signed it (`held`), and `200` when it signed at once (`changed`). It is read as the web reads it (`web/src/pages/org-chart/ui/tabs/state/talk/talkCustodyChanges.ts`): an answer of neither
/// shape is a failed write, never a change taken for made.
public enum TalkCustodyAnswer: Decodable, Equatable, Sendable {
    case held(pending: String)
    case changed(org: String, team: String, version: Int)

    private enum Keys: String, CodingKey { case pending, message, org, team, version }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        if container.contains(.pending) {
            let pending = try container.decode(String.self, forKey: .pending)
            // The node's own message is read so that an answer without one is no held change; the app says its own words (`Ja.TalkCustody`), never the node's.
            guard !pending.isEmpty, try !container.decode(String.self, forKey: .message).isEmpty, !container.contains(.version) else {
                throw DecodingError.dataCorruptedError(forKey: .pending, in: container, debugDescription: "a held change that is not one")
            }
            self = .held(pending: pending)
            return
        }
        let version = try container.decode(Int.self, forKey: .version)
        guard version >= 0 else {
            throw DecodingError.dataCorruptedError(forKey: .version, in: container, debugDescription: "a version below 0")
        }
        self = .changed(org: try container.decode(String.self, forKey: .org), team: try container.decode(String.self, forKey: .team), version: version)
    }

    /// The answer for the org and the team that were asked: a signed version of another org or team is not this change.
    func checked(org: String, team: String) throws -> TalkCustodyAnswer {
        if case .changed(let answered, let answeredTeam, _) = self, answered != org || answeredTeam != team {
            throw NodeError.unreadable("a signed talk custody change of another org or team")
        }
        return self
    }
}
