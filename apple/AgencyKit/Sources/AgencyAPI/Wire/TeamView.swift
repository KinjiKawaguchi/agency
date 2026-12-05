import AgencyProtocol
import Foundation

/// What a team runtime reports about its team.
public struct TeamView: Decodable, Equatable, Sendable {
    public let org: String
    public let team: String
    @Shown public private(set) var label: String
    public let generatedAt: Instant
    public let people: [PersonStatus]
    public let requests: [Request]
    public let work: [WorkItem]
    public let epics: [EpicForecast]
}

public struct PersonStatus: Decodable, Equatable, Sendable {
    public enum Kind: String, OpenWireEnum { case agent, human, unknown }
    public enum Role: String, OpenWireEnum { case lead, member, unknown }
    public enum State: String, OpenWireEnum { case working, idle, away, unknown }

    /// The team runtime's own name for them.
    public let id: String
    @Shown public private(set) var label: String
    public let kind: Kind
    public let role: Role
    public let state: State
    public let since: Instant?
    public let waitingOn: WaitingOn?
    @Shown public private(set) var status: String
    /// What they hold, as item references: each is shown without the characters that can reorder the line it is drawn in.
    @ShownList public private(set) var holding: [String]
    /// The target a message to this participant names, as the team's runtime gives it, for an agent only. Read it through `talkTarget`.
    public let talkWith: String?

    /// The `talkWith` a client may offer and a message may name: only an agent's, and only one that fits the rule. A runtime's other value is not
    /// offered, never repaired.
    public var talkTarget: String? {
        guard kind == .agent, let talkWith, MessageBody.isTalkWith(talkWith) else { return nil }
        return talkWith
    }
}

/// Who has to act before this person can continue.
public enum WaitingOn: Decodable, Equatable, Sendable {
    case person(String)
    case lead
    /// Someone else a newer runtime names: read, so that the person's other facts still read.
    case unknown(String)

    private enum Keys: String, CodingKey { case kind, person }

    public init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: Keys.self)
        switch try container.decode(String.self, forKey: .kind) {
        case "person": self = .person(try container.decode(String.self, forKey: .person))
        case "lead": self = .lead
        case let other: self = .unknown(other)
        }
    }
}

/// Something the team asks a person to decide or answer.
public struct Request: Decodable, Equatable, Sendable {
    public enum Kind: String, OpenWireEnum { case question, proposal, pendingDecision, unknown }

    public let id: String
    public let kind: Kind
    @ShownWithRaw public private(set) var title: String
    /// Plain text: the background needed to decide.
    @ShownText public private(set) var context: String
    /// Markdown body of a proposal.
    @ShownTextIfPresent public private(set) var document: String?

    /// The title as the runtime wrote it, for what is sent back to the node (the decision log's title): never the shown one.
    public var rawTitle: String { $title }
    /// The drafter by the team runtime's name, as the runtime wrote it: it finds the person who has that name, so it is never changed.
    /// A screen that draws it as a name draws `shownFrom`.
    public let from: String
    /// The addressee by the team runtime's name (as written, like `from`); absent means the team's owner. A screen draws `shownTo`.
    public let to: String?
    public let createdAt: Instant
    public let issue: String?
    public let blocks: [String]
    public let options: [RequestOption]
    /// Earlier messages, oldest first.
    public let thread: [ThreadMessage]?
    /// What a reader who knows nothing of the team needs to decide, when the author wrote it (the capability `richRequests`); `context` holds the same as text.
    /// Never an error: one that does not parse is `nil`.
    @LenientExplanation public private(set) var explanation: Explanation?
    /// Exactly the `kind` and `target` of the envelope that answers it.
    public let answerWith: AnswerWith

    /// `from` as a screen draws it: without the characters that can reorder what is around it.
    public var shownFrom: String { NodeLabel.shown(from) }
    /// `to` as a screen draws it.
    public var shownTo: String? { to.map(NodeLabel.shown) }
}

public struct RequestOption: Decodable, Equatable, Sendable {
    public let key: String
    @ShownTextWithRaw public private(set) var text: String
    public let isRecommended: Bool
    @ShownTextIfPresent public private(set) var detail: String?

    /// The text as the runtime wrote it, for what is sent back to the node (the option's label in the decision log): never the shown one.
    public var rawText: String { $text }
}

public struct ThreadMessage: Decodable, Equatable, Sendable {
    /// The runtime's name for who wrote it, as written. A screen draws `shownFrom`.
    public let from: String
    @ShownText public private(set) var text: String
    /// What was chosen, in the words of the option: drawn as the team wrote it, without the characters that can reorder the line.
    @ShownIfPresent public private(set) var choice: String?
    /// The org member who decided, when the message carries a decision: their member id, the account id of the one who decided, and not a participant name. Absent on a message the
    /// team wrote. A message is the reader's own exactly when this is the reader's account id (`Me.account.id`), and never by comparing `from` with the viewer.
    public let by: String?
    public let at: Instant

    /// `from` as a screen draws it.
    public var shownFrom: String { NodeLabel.shown(from) }
}

public struct AnswerWith: Decodable, Equatable, Sendable {
    public let kind: DecisionEnvelope.Kind
    public let target: String

    public init(kind: DecisionEnvelope.Kind, target: String) {
        self.kind = kind
        self.target = target
    }
}

public struct WorkItem: Decodable, Equatable, Sendable {
    public enum Status: String, OpenWireEnum { case backlog, next, inProgress, release, done, unknown }

    /// The work item's item reference: an opaque string the team's harness chooses. A screen draws it as it is here; `rawRef` is what a row is told apart by.
    @ShownWithRaw public private(set) var ref: String
    @Shown public private(set) var title: String
    public let status: Status
    /// Who holds it, by the team runtime's name. A screen draws it as it is here; `rawAssignee` finds the participant who has that name.
    @ShownWithRawIfPresent public private(set) var assignee: String?
    public let blocked: Blocked?
    /// The epic's item reference, as drawn.
    @ShownIfPresent public private(set) var epic: String?
    public let points: Int?
    public let eta: Eta?
    /// When the item first reached done; left out while it is not done and when it is not known.
    public let doneAt: Instant?

    /// The reference as the runtime wrote it, to tell items apart: never drawn.
    public var rawRef: String { $ref }
    /// The assignee as the runtime wrote it, to find the participant who has that name: never drawn.
    public var rawAssignee: String? { $assignee }
}

public enum BlockedReason: String, OpenWireEnum {
    case needsDecision, external, waitingOnPrevious, timeOrEquipment, unknown
}

public struct Blocked: Decodable, Equatable, Sendable {
    public let reason: BlockedReason
    /// A calendar date, `YYYY-MM-DD`.
    public let since: String
}

public struct Eta: Decodable, Equatable, Sendable {
    public let p50: Instant
    public let p80: Instant
    /// How the forecast was made, in the team's words.
    @Shown public private(set) var basis: String
    public let isOverBudget: Bool
}

public struct EpicForecast: Decodable, Equatable, Sendable {
    /// The epic's item reference: drawn as it is here; `rawRef` tells epics apart.
    @ShownWithRaw public private(set) var ref: String
    @Shown public private(set) var title: String
    public let total: Int
    public let done: Int
    public let doing: Int
    public let remainingPoints: Int
    public let blocked: [BlockedCount]
    public let forecast: Forecast?
    /// When the epic's last child reached done: present only once `done` equals `total`.
    public let doneAt: Instant?
    /// Why there is no forecast, in the team's words.
    @Shown public private(set) var basis: String

    /// The reference as the runtime wrote it, to tell epics apart: never drawn.
    public var rawRef: String { $ref }

    /// A finished epic: a runtime may keep it for a while so that `doneAt` can be read. It has nothing doing,
    /// nothing remaining and no forecast, and is shown as finished, after the open epics.
    public var isFinished: Bool { doneAt != nil || (total > 0 && done >= total) }
}

public struct BlockedCount: Decodable, Equatable, Sendable {
    public let reason: BlockedReason
    public let count: Int
}

public struct Forecast: Decodable, Equatable, Sendable {
    public let days: Int
    public let at: Instant
}
