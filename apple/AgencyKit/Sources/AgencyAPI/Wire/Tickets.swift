import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/tickets`: the owner's tickets of an org (`docs/protocol.md`, "Tickets"). Each team's runtime reads its board and the node
/// joins the teams' answers; the app only draws them, in the order of their effective priority, which the runtime works out.
public struct OrgTicketsAnswer: Decodable, Equatable, Sendable {
    public let org: String
    public let generatedAt: String
    /// Each team's answer, which names its team.
    public let teams: [TeamTickets]
    /// The teams that have no answer here, with the node's reason.
    public let unavailable: [TicketsUnavailable]

    public init(org: String, generatedAt: String, teams: [TeamTickets], unavailable: [TicketsUnavailable]) {
        self.org = org
        self.generatedAt = generatedAt
        self.teams = teams
        self.unavailable = unavailable
    }
}

/// One team's epics, each with every child, and its tickets in no epic.
public struct TeamTickets: Decodable, Equatable, Sendable {
    public let org: String
    /// The org's team id (not the board's Team value, which each ticket carries).
    public let team: String
    public let generatedAt: String
    public let epics: [TicketEpic]
    public let withoutEpic: [Ticket]
    /// Where a ticket in no epic is made (`createTicket`'s `target`); given only where the team's runtime makes tickets and its node takes the kind. Never made up.
    public let createWith: String?

    public init(org: String, team: String, generatedAt: String, epics: [TicketEpic], withoutEpic: [Ticket], createWith: String? = nil) {
        self.org = org
        self.team = team
        self.generatedAt = generatedAt
        self.epics = epics
        self.withoutEpic = withoutEpic
        self.createWith = createWith
    }
}

/// A team that has no tickets here, and why, in the node's words.
public struct TicketsUnavailable: Decodable, Equatable, Sendable {
    public let team: String
    @Shown public private(set) var reason: String

    public init(team: String, reason: String) {
        self.team = team
        self.reason = reason
    }
}

/// The order in which work is handed out (`docs/glossary.md`, "Priority"). A word this app does not know is `unknown`.
public enum TicketPriority: String, OpenWireEnum, CaseIterable {
    case highest, high, medium, low, deferred, unknown
}

/// A ticket's board status; a closed ticket is `done`. A word this app does not know is `unknown`.
public enum TicketStatus: String, OpenWireEnum {
    case backlog, next, inProgress, release, done, unknown
}

/// One ticket as the board has it.
public struct Ticket: Decodable, Equatable, Sendable, Identifiable {
    /// The ticket's item reference: an opaque string the team's harness chooses. Nothing parses it. A screen draws it as it is here; `rawRef` tells tickets apart.
    @ShownWithRaw public private(set) var ref: String
    @Shown public private(set) var title: String
    public let status: TicketStatus
    /// The board's Team option, as text.
    @ShownIfPresent public private(set) var team: String?
    /// Who holds it: a name of the team's runtime.
    @ShownIfPresent public private(set) var assignee: String?
    public let points: Int?
    /// The ticket's own priority on the board.
    public let priority: TicketPriority?
    /// What its work is ordered by: its own priority, else its epic's.
    public let effectivePriority: TicketPriority?
    /// The target a priority decision names; given only for a ticket whose priority the runtime can write.
    public let prioritizeWith: String?
    public let pullRequests: [OpenPullRequest]

    /// The reference as the runtime wrote it, to tell tickets apart: never drawn.
    public var rawRef: String { $ref }
    public var id: String { rawRef }

    public init(
        ref: String, title: String, status: TicketStatus, team: String? = nil, assignee: String? = nil, points: Int? = nil,
        priority: TicketPriority? = nil, effectivePriority: TicketPriority? = nil, prioritizeWith: String? = nil, pullRequests: [OpenPullRequest] = []
    ) {
        self.ref = ref
        self.title = title
        self.status = status
        self.team = team
        self.assignee = assignee
        self.points = points
        self.priority = priority
        self.effectivePriority = effectivePriority
        self.prioritizeWith = prioritizeWith
        self.pullRequests = pullRequests
    }
}

/// An epic: a ticket of its own, and its children, open and closed.
public struct TicketEpic: Decodable, Equatable, Sendable, Identifiable {
    public let ticket: Ticket
    public let children: [Ticket]
    /// Where a ticket under this epic is made; given only where the team's runtime makes tickets under an epic.
    public let createWith: String?

    public var id: String { ticket.rawRef }

    public init(ticket: Ticket, children: [Ticket], createWith: String? = nil) {
        self.ticket = ticket
        self.children = children
        self.createWith = createWith
    }

    private enum Keys: String, CodingKey { case children, createWith }

    public init(from decoder: any Decoder) throws {
        ticket = try Ticket(from: decoder)
        let container = try decoder.container(keyedBy: Keys.self)
        children = try container.decode([Ticket].self, forKey: .children)
        createWith = try container.decodeIfPresent(String.self, forKey: .createWith)
    }
}

/// An open pull request of a ticket, named as GitHub names it.
public struct OpenPullRequest: Decodable, Equatable, Sendable {
    @Shown public private(set) var repo: String
    public let number: Int
    @Shown public private(set) var title: String

    public init(repo: String, number: Int, title: String) {
        self.repo = repo
        self.number = number
        self.title = title
    }
}
