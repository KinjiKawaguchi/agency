import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/teams/<team>/view`: a team's view, who the viewer is in it, and how fresh it is.
public struct TeamSnapshot: Decodable, Equatable, Sendable {
    public let view: TeamView
    /// The viewer's name in the team's runtime.
    public let viewer: String?
    /// The ids of the requests that are the viewer's to decide. Clients use this and never work it out from `to`.
    public let mine: [String]
    /// The ids of the people whose `waitingOn` is the viewer.
    public let waitingOnViewer: [String]
    /// For each of the viewer's requests that is addressed to a seat or an external party the viewer answers for: the request id and
    /// the label of whom it is for, as the org's definition has it. Absent when there is none. Clients show it and never work it out.
    @ShownValuesIfPresent public private(set) var relayedFor: [String: String]?
    /// Which of the view's `people` are agents of the org: the participant's runtime name and the org agent's id. Absent when there is none, and for a guest.
    public let agentParties: [Party]?
    /// Which of the view's `people` are people of the org: the participant's runtime name and the org person's id. Absent when there is none, for a guest, and from a node that
    /// does not send it, which is read as unknown.
    public let personParties: [Party]?
    /// The ids of the requests the node filed itself because a plugin's rule is broken (the author `rules`): the node's own record, never worked out from the author's name, which a team's
    /// runtime can write too. Left out when there is none, for a team on another node, and by a node that does not send it, which is read as none.
    public let ruleRequests: [String]?
    public let source: Source
    /// The account that read this snapshot (`Me.account.id`), put here by the one reader of teams (`TeamReader`); the node does not send it. A message of the thread is the reader's own
    /// when its `by` is this.
    public private(set) var reader: String?

    private enum CodingKeys: String, CodingKey { case view, viewer, mine, waitingOnViewer, relayedFor, agentParties, personParties, ruleRequests, source }

    /// A participant of the team that is an agent or a person of the org.
    public struct Party: Decodable, Equatable, Sendable {
        /// The participant's name in the team's runtime (a `PersonStatus.id`).
        public let name: String
        /// The org agent's or person's id (a `ChartMember.id`).
        public let id: String

        public init(name: String, id: String) {
            self.name = name
            self.id = id
        }
    }

    public enum Source: Decodable, Equatable, Sendable {
        case local
        /// A copy from the team's node; `error` says why the last read failed, and `errorCode` says it as a code the app can put in its own words: `nil` when the node gave none (an older
        /// node), `unknown` for a code the app does not know.
        case replica(fetchedAt: Instant?, triedAt: Instant, error: String?, errorCode: ReasonCode?)
        /// A source a newer node names: its view is read and shown as the node gave it, with no word on its age.
        case unknown(String)

        private enum Keys: String, CodingKey { case kind, fetchedAt, triedAt, error, errorCode }

        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Keys.self)
            switch try container.decode(String.self, forKey: .kind) {
            case "local":
                self = .local
            case "replica":
                self = .replica(
                    fetchedAt: try container.decodeIfPresent(Instant.self, forKey: .fetchedAt),
                    triedAt: try container.decode(Instant.self, forKey: .triedAt),
                    error: try container.decodeIfPresent(String.self, forKey: .error).map(NodeLabel.shownText),
                    errorCode: try container.decodeIfPresent(ReasonCode.self, forKey: .errorCode)
                )
            case let other:
                self = .unknown(other)
            }
        }
    }
}
