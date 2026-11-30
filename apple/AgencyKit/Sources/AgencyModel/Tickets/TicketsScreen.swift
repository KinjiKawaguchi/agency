import AgencyAPI
import Foundation

/// A ticket as the screen draws it: every word worked out here, so that the view only places them and both platforms say the same.
public struct TicketLine: Equatable, Identifiable, Sendable {
    /// The org team and the reference: a reference is the team's harness's own, so two teams may use the same one.
    public let id: String
    /// The org and the org team whose runtime answered for it: a priority decision goes to that team, whose runtime writes the board.
    public let org: String
    public let team: String
    /// The target a priority decision names, given by the runtime only for a ticket whose priority it can write: no pick is offered without
    /// it, and none is made up.
    public let prioritizeWith: String?
    public let title: String
    public let ref: String
    /// Its priority as the screen says it: its own, "… (from its epic)", or none.
    public let priority: String
    /// Whether its work is handed out: not when it is Deferred or has no priority.
    public let isHandedOut: Bool
    /// Its status, the board's Team, who holds it and its points, in that order; what the node left out is not said.
    public let facts: [String]
    /// Its open pull requests, `owner/name#number` and the title.
    public let pullRequests: [String]
    /// Whether it is done: a group draws its done tickets apart, folded to their count.
    public let isDone: Bool

    init(org: String, team: String, ticket: Ticket) {
        id = "\(team)/\(ticket.ref)"
        self.org = org
        self.team = team
        prioritizeWith = ticket.prioritizeWith
        title = ticket.title
        ref = ticket.ref
        let group = TicketGroup(ticket.effectivePriority)
        let name = Ja.Tickets.group(group)
        priority = TicketsOrder.source(of: ticket) == .epic ? Ja.Tickets.fromEpic(name) : name
        isHandedOut = group.isHandedOut
        facts = [Ja.Tickets.status(ticket.status)]
            + (ticket.team.map { [Ja.Tickets.team($0)] } ?? [])
            + [ticket.assignee.map(Ja.Tickets.heldBy) ?? Ja.Tickets.unheld]
            + (ticket.points.map { [Ja.Tickets.points($0)] } ?? [])
        pullRequests = ticket.pullRequests.map { "\($0.repo)#\($0.number) \($0.title)" }
        isDone = ticket.status == .done
    }
}

/// An epic as the screen draws it, with every child.
public struct EpicLine: Equatable, Identifiable, Sendable {
    public let ticket: TicketLine
    /// How many children are done, out of how many.
    public let progress: String
    public let children: [TicketLine]

    public var id: String { ticket.id }

    init(org: String, team: String, epic: TicketEpic) {
        ticket = TicketLine(org: org, team: team, ticket: epic.ticket)
        let (done, total) = TicketsOrder.progress(of: epic)
        progress = Ja.Tickets.progress(done: done, total: total)
        children = epic.children.map { TicketLine(org: org, team: team, ticket: $0) }
    }
}

/// One group of the screen: a priority's name and what is in it.
public struct TicketSection<Line: Equatable & Sendable & Identifiable>: Equatable, Identifiable, Sendable {
    public let group: TicketGroup
    public let title: String
    /// Every line of the group, in the node's order.
    public let lines: [Line]
    /// The lines that are not done, and the done ones, each in the node's order. A team's board keeps its closed tickets for good, so a group can hold
    /// thousands of done ones around a few open: the open ones are drawn as they are and the done ones apart, folded to their count.
    public let openLines: [Line]
    public let doneLines: [Line]

    public var id: TicketGroup { group }

    init(group: TicketGroup, title: String, lines: [Line], isDone: (Line) -> Bool = { _ in false }) {
        self.group = group
        self.title = title
        self.lines = lines
        openLines = lines.filter { !isDone($0) }
        doneLines = lines.filter(isDone)
    }

    /// More than `TicketsScreenContent.foldAbove` open lines are not opened in full straight away, even if drawn lazily: a team that keeps thousands of
    /// open tickets in no epic would have them all counted, laid out and read out when the page opens. They are folded to their count, and the owner
    /// opens it.
    public var isFolded: Bool { openLines.count > TicketsScreenContent.foldAbove }

    /// The title of the fold of the open lines, with how many it holds.
    public var foldedTitle: String { Ja.Tickets.open(openLines.count) }

    /// The title of the fold of the done lines, with how many it holds.
    public var doneTitle: String { Ja.Tickets.done(doneLines.count) }
}

/// What the screen draws for one org, in order: the teams that are not here, the epics by priority, the finished epics folded, the
/// tickets in no epic by priority.
public struct TicketsScreenContent: Equatable, Sendable {
    /// How many lines a group may have and still be drawn open; a longer one is folded to its count (`TicketSection.isFolded`).
    public static let foldAbove = 100

    /// Said above the org's rows when they are not this refresh's: the earlier rows with when they were read and why they were not read again,
    /// or, for an org never read, why it could not be. `nil` when the org was read now.
    public let notice: String?
    /// The teams whose tickets are not here, with the node's reason: said first, so that a team that did not answer is never taken for one
    /// with nothing to do.
    public let missing: [String]
    public let epicSections: [TicketSection<EpicLine>]
    /// The title of the fold, with how many it holds; `nil` when no epic is finished.
    public let finishedTitle: String?
    public let finished: [EpicLine]
    public let looseSections: [TicketSection<TicketLine>]

    /// No team reported an epic or a ticket. An org that could not be read is not empty: its notice says why.
    public let isEmpty: Bool

    public init(_ org: OrgTickets) {
        notice = Self.notice(org)
        isEmpty = org.isEmpty
        missing = (org.answer?.unavailable ?? []).map { Ja.Tickets.missing(team: $0.team, reason: $0.reason) }
        epicSections = org.openEpics.map { group in
            TicketSection(group: group.group, title: Ja.Tickets.group(group.group), lines: group.items.map { EpicLine(org: org.id, team: $0.team, epic: $0.item) })
        }
        finished = org.finishedEpics.map { EpicLine(org: org.id, team: $0.team, epic: $0.item) }
        finishedTitle = finished.isEmpty ? nil : Ja.Tickets.finished(finished.count)
        looseSections = org.withoutEpic.map { group in
            TicketSection(group: group.group, title: Ja.Tickets.group(group.group), lines: group.items.map { TicketLine(org: org.id, team: $0.team, ticket: $0.item) }, isDone: \.isDone)
        }
    }

    private static func notice(_ org: OrgTickets) -> String? {
        guard let failure = org.failure else { return nil }
        guard let readAt = org.readAt, org.answer != nil else { return Ja.Tickets.unreadable(failure) }
        return Ja.Tickets.stale(readAt: JaFormat.dateTime(readAt), reason: failure)
    }
}
