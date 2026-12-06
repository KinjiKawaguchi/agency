import AgencyProtocol
import Foundation

/// `GET /api/conversations`: the agents the account may talk to, in every team it may write in, and the teams whose agents the node could not
/// read (`docs/protocol.md`, "Conversations with agents"). The app only draws it: which agents there are, in what order, and whether a team was
/// read are the node's. A list with no agent says "no agent takes messages" only when `unavailable` is empty.
public struct ConversationList: Decodable, Equatable, Sendable {
    /// Newest conversation first; the agents with none after, in the order of their teams' views.
    public let agents: [TalkableAgent]
    public let unavailable: [UnreadTeam]

    public init(agents: [TalkableAgent], unavailable: [UnreadTeam]) {
        self.agents = agents
        self.unavailable = unavailable
    }

    /// The list with the count the node gave for one agent put in its row, every other row as it was.
    public func with(unread: Int, org: String, team: String, talkWith: String) -> ConversationList {
        ConversationList(
            agents: agents.map { $0.org == org && $0.team == team && $0.talkWith == talkWith ? $0.with(unread: unread) : $0 }, unavailable: unavailable
        )
    }

    private enum CodingKeys: String, CodingKey { case agents, unavailable }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        // An agent whose target does not fit its rule is left out, not shown: no route that is safe to build could open it.
        agents = try container.decode([TalkableAgent.Candidate].self, forKey: .agents).compactMap(\.agent)
        unavailable = try container.decode([UnreadTeam].self, forKey: .unavailable)
    }
}

/// A team whose agents the node could not read now (its view failed, or it was not read yet).
public struct UnreadTeam: Decodable, Equatable, Hashable, Sendable {
    public let org: String
    public let team: String

    public init(org: String, team: String) {
        self.org = org
        self.team = team
    }
}

/// An agent of a team that its runtime offers (`talkWith`) and that the account may write to (the team's owner).
public struct TalkableAgent: Decodable, Equatable, Sendable, Identifiable {
    public let org: String
    public let team: String
    @Shown public private(set) var teamLabel: String
    /// The target a message names, and the conversation's key in its route.
    public let talkWith: String
    @Shown public private(set) var label: String
    /// What the team's runtime says the agent is doing; `nil` when it says nothing or has not been read, which is never drawn as idle.
    public let state: PersonStatus.State?
    /// The org's agent (`agents[]` of a definition in units) this participant is, when the team's node names one.
    public let orgAgent: String?
    /// The conversation's last entry, when there is one.
    public let last: LastEntry?
    /// A message of the account's was delivered, or waits, and no reply has come after it.
    public let isAwaitingReply: Bool
    /// How many of the agent's replies the account has not read, as the node counts them (capability `conversationUnread`): `nil` when the node keeps no read marks or gave
    /// no whole number from 0, so it is never 0 by default and never counted by the app.
    public let unread: Int?
    /// The newest entry that holds the words searched for (`POST /api/conversations/search`, capability `conversationSearch`); `nil` in the list as it is read, and for an agent
    /// that matches by its name or its team only.
    public let hit: SearchHit?
    /// The key custodies a device must have for the team's node to take its messages, so that the app says before anyone writes whether this device can. Empty when
    /// the node names none: the team's setting is wrong and messages to its agents are off. A custody this app does not know (a newer release's) is left out.
    public let takesCustody: [Custody]

    public var id: String { "\(org)/\(team)/\(talkWith)" }

    private enum CodingKeys: String, CodingKey { case org, team, teamLabel, talkWith, label, state, orgAgent, last, isAwaitingReply, unread, hit, takesCustody }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        org = try container.decode(String.self, forKey: .org)
        team = try container.decode(String.self, forKey: .team)
        _teamLabel = try container.decode(Shown.self, forKey: .teamLabel)
        talkWith = try container.decode(String.self, forKey: .talkWith)
        _label = try container.decode(Shown.self, forKey: .label)
        state = try container.decodeIfPresent(PersonStatus.State.self, forKey: .state)
        orgAgent = try container.decodeIfPresent(String.self, forKey: .orgAgent)
        last = try container.decodeIfPresent(LastEntry.self, forKey: .last)
        isAwaitingReply = try container.decode(Bool.self, forKey: .isAwaitingReply)
        // Anything that is not a whole number from 0 is no count: it is left out, as the web does, and never read as 0.
        unread = (try? container.decodeIfPresent(Int.self, forKey: .unread)).flatMap { $0 }.flatMap { $0 >= 0 ? $0 : nil }
        hit = try container.decodeIfPresent(SearchHit.self, forKey: .hit)
        let named = try container.decodeIfPresent([String].self, forKey: .takesCustody) ?? []
        takesCustody = named.compactMap(Custody.init(rawValue:)).filter { $0 != .unknown }
    }

    public init(
        org: String, team: String, teamLabel: String, talkWith: String, label: String, state: PersonStatus.State? = nil,
        orgAgent: String? = nil, last: LastEntry? = nil, isAwaitingReply: Bool, unread: Int? = nil, hit: SearchHit? = nil, takesCustody: [Custody] = []
    ) {
        self.org = org
        self.team = team
        self.teamLabel = teamLabel
        self.talkWith = talkWith
        self.label = label
        self.state = state
        self.orgAgent = orgAgent
        self.last = last
        self.isAwaitingReply = isAwaitingReply
        self.unread = unread
        self.hit = hit
        self.takesCustody = takesCustody
    }

    /// The same agent with the count the node gave after a read mark moved: the node's number, never the app's.
    public func with(unread: Int) -> TalkableAgent {
        TalkableAgent(
            org: org, team: team, teamLabel: teamLabel, talkWith: talkWith, label: label, state: state, orgAgent: orgAgent, last: last,
            isAwaitingReply: isAwaitingReply, unread: unread, hit: hit, takesCustody: takesCustody
        )
    }

    /// An agent of the list as it is read: `nil` for one whose target does not fit the rule. Anything else that is wrong with it is a failure of the answer.
    struct Candidate: Decodable {
        let agent: TalkableAgent?

        init(from decoder: any Decoder) throws {
            let target = try decoder.container(keyedBy: TargetKey.self).decode(String.self, forKey: .talkWith)
            agent = MessageBody.isTalkWith(target) ? try TalkableAgent(from: decoder) : nil
        }

        private enum TargetKey: String, CodingKey { case talkWith }
    }
}

/// The newest entry of a conversation that holds the words searched for, with its words as one line around the match (`docs/protocol.md`, "The list of conversations").
public struct SearchHit: Decodable, Equatable, Sendable {
    public let id: String
    public let at: Instant
    public let kind: LastEntry.Kind
    @ShownText public private(set) var text: String

    public init(id: String, at: Instant, kind: LastEntry.Kind, text: String) {
        self.id = id
        self.at = at
        self.kind = kind
        self.text = text
    }

    private enum CodingKeys: String, CodingKey { case id, at, kind, text }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        id = try container.decode(String.self, forKey: .id)
        at = try container.decode(Instant.self, forKey: .at)
        kind = try container.decode(LastEntry.Kind.self, forKey: .kind)
        _text = try container.decode(ShownText.self, forKey: .text)
    }
}

/// `POST .../conversations/<target>/read`: the conversation's replies after the read mark, as the node counts them.
public struct ReadMarked: Decodable, Equatable, Sendable {
    public let unread: Int

    public init(unread: Int) { self.unread = unread }
}

/// When a conversation last moved and how.
public struct LastEntry: Decodable, Equatable, Sendable {
    public enum Kind: String, OpenWireEnum { case message, reply, unknown }

    public let at: Instant
    public let kind: Kind

    public init(at: Instant, kind: Kind) {
        self.at = at
        self.kind = kind
    }
}

/// `GET /api/orgs/<org>/teams/<team>/conversations/<talkWith>`: one conversation of the account with one agent, oldest entry first.
public struct ConversationAnswer: Decodable, Equatable, Sendable {
    public let org: String
    public let team: String
    @Shown public private(set) var teamLabel: String
    public let talkWith: String
    @Shown public private(set) var label: String
    public let state: PersonStatus.State?
    /// When the home node last read the conversation from the team's node. `nil` until it has: the screen then says it is being read, never "no messages".
    public let readAt: Instant?
    public let isAwaitingReply: Bool
    public let entries: [ConversationItem]

    private enum CodingKeys: String, CodingKey { case org, team, teamLabel, talkWith, label, state, readAt, isAwaitingReply, entries }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        org = try container.decode(String.self, forKey: .org)
        team = try container.decode(String.self, forKey: .team)
        _teamLabel = try container.decode(Shown.self, forKey: .teamLabel)
        let target = try container.decode(String.self, forKey: .talkWith)
        guard MessageBody.isTalkWith(target) else {
            throw DecodingError.dataCorruptedError(forKey: .talkWith, in: container, debugDescription: "not a conversation's target")
        }
        talkWith = target
        _label = try container.decode(Shown.self, forKey: .label)
        state = try container.decodeIfPresent(PersonStatus.State.self, forKey: .state)
        readAt = try container.decodeIfPresent(Instant.self, forKey: .readAt)
        isAwaitingReply = try container.decode(Bool.self, forKey: .isAwaitingReply)
        // An entry of a kind this app does not know is left out; a known one that is malformed fails the answer.
        entries = try container.decode([ConversationItem.Candidate].self, forKey: .entries).compactMap(\.item)
    }

    public init(
        org: String, team: String, teamLabel: String, talkWith: String, label: String, state: PersonStatus.State? = nil,
        readAt: Instant? = nil, isAwaitingReply: Bool, entries: [ConversationItem]
    ) {
        self.org = org
        self.team = team
        self.teamLabel = teamLabel
        self.talkWith = talkWith
        self.label = label
        self.state = state
        self.readAt = readAt
        self.isAwaitingReply = isAwaitingReply
        self.entries = entries
    }
}

/// Where a message the node took is (see "Kept message" in the glossary).
public enum MessageState: String, OpenWireEnum {
    /// The node holds it and the agent's session does not have it yet.
    case queued
    /// The agent's session has it.
    case delivered
    /// It did not reach the session within an hour of being written, and is never delivered after.
    case expired
    case refused
    case unknown
}

/// An entry of a conversation: the account's message with where it is, the agent's reply, or a reply held back.
public enum ConversationItem: Equatable, Sendable, Identifiable {
    case message(id: String, at: Instant, text: String, state: MessageState, reason: String?)
    /// `isWrittenAgain`: the agent wrote it after a held reply answered one of the owner's messages. Only `true` says it, as the web reads it.
    case reply(id: String, at: Instant, text: String, inReplyTo: [String], isWrittenAgain: Bool)
    /// A reply the agent's harness held back because it looked as if it held a secret: no text, and the screen says so in words of its own.
    case held(id: String, at: Instant, inReplyTo: [String])

    public var id: String {
        switch self {
        case .message(let id, _, _, _, _), .reply(let id, _, _, _, _), .held(let id, _, _): id
        }
    }

    public var at: Instant {
        switch self {
        case .message(_, let at, _, _, _), .reply(_, let at, _, _, _), .held(_, let at, _): at
        }
    }

    /// An entry as it is read: `nil` for a kind this app does not know.
    struct Candidate: Decodable {
        let item: ConversationItem?

        init(from decoder: any Decoder) throws {
            let kind = try decoder.container(keyedBy: Fields.self).decode(String.self, forKey: .kind)
            switch kind {
            case "message": item = try Message(from: decoder).item
            case "reply": item = try Reply(from: decoder).item
            case "held": item = try Held(from: decoder).item
            default: item = nil
            }
        }

        private enum Fields: String, CodingKey { case kind }

        private struct Message: Decodable {
            let id: String
            let at: Instant
            @ShownText var text: String
            let state: MessageState
            @ShownIfPresent var reason: String?
            var item: ConversationItem { .message(id: id, at: at, text: text, state: state, reason: reason) }
        }

        private struct Reply: Decodable {
            let id: String
            let at: Instant
            @ShownText var text: String
            let inReplyTo: [String]
            let isWrittenAgain: Bool
            var item: ConversationItem { .reply(id: id, at: at, text: text, inReplyTo: inReplyTo, isWrittenAgain: isWrittenAgain) }

            private enum Keys: String, CodingKey { case id, at, text, inReplyTo, isWrittenAgain }

            init(from decoder: any Decoder) throws {
                let container = try decoder.container(keyedBy: Keys.self)
                id = try container.decode(String.self, forKey: .id)
                at = try container.decode(Instant.self, forKey: .at)
                _text = try container.decode(ShownText.self, forKey: .text)
                inReplyTo = try container.decode([String].self, forKey: .inReplyTo)
                // Any other value than `true` is no say, and the entry is kept.
                isWrittenAgain = (try? container.decodeIfPresent(Bool.self, forKey: .isWrittenAgain)) == true
            }
        }

        private struct Held: Decodable {
            let id: String
            let at: Instant
            let inReplyTo: [String]
            var item: ConversationItem { .held(id: id, at: at, inReplyTo: inReplyTo) }
        }
    }
}

/// What the node answers a message that it kept (`POST /api/orgs/<org>/teams/<team>/messages`): kept and on its way (202), or already taken where it was
/// going (200). A refusal is an error with the node's reason.
public struct MessageResult: Decodable, Equatable, Sendable {
    public enum Outcome: String, OpenWireEnum { case queued, delivered, unknown }

    public let outcome: Outcome
}
