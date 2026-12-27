import AgencyAPI
import Foundation

/// A group of the screen of all the work: one effective priority, or none. The order is the order work is handed out in (`docs/glossary.md`,
/// "Priority"), as the web's `pages/org-chart/ui/tabs/tasks/order.ts` has it: Highest first, a word the app does not know before none.
public enum TicketGroup: Hashable, Sendable {
    case priority(TicketPriority)
    case none

    public static let order: [TicketGroup] = [.priority(.highest), .priority(.high), .priority(.medium), .priority(.low), .priority(.deferred), .priority(.unknown), .none]

    /// The group of an effective priority, or of none.
    public init(_ priority: TicketPriority?) {
        self = priority.map { .priority($0) } ?? .none
    }

    /// Whether work in this group is handed out: not Deferred, and not when it has no priority.
    public var isHandedOut: Bool {
        switch self {
        case .priority(.deferred), .none: false
        case .priority: true
        }
    }
}

/// A ticket or an epic on the screen, and the org team whose node answered for it (the team a priority decision goes to).
public struct Placed<Item: Equatable & Sendable>: Equatable, Sendable {
    public let team: String
    public let item: Item

    public init(team: String, item: Item) {
        self.team = team
        self.item = item
    }
}

/// One group of the screen with what is in it, in the order the node gave.
public struct Grouped<Item: Equatable & Sendable>: Equatable, Sendable {
    public let group: TicketGroup
    public let items: [Placed<Item>]
}

/// Where a ticket's place in the order comes from: its own priority, its epic's, or nowhere.
public enum PrioritySource: Equatable, Sendable {
    case own, epic, none
}

/// The order of the screen of all the work. It works out no priority of its own: the runtime gave each ticket its effective one.
public enum TicketsOrder {
    /// `items` in the groups of `TicketGroup.order`, leaving out the groups that hold nothing.
    public static func grouped<Item>(_ items: [Placed<Item>], priority: (Item) -> TicketPriority?) -> [Grouped<Item>] {
        TicketGroup.order.compactMap { group in
            let held = items.filter { TicketGroup(priority($0.item)) == group }
            return held.isEmpty ? nil : Grouped(group: group, items: held)
        }
    }

    /// Every epic of the answer, team by team in the order the node gave.
    public static func epics(of answer: OrgTicketsAnswer) -> [Placed<TicketEpic>] {
        answer.teams.flatMap { team in team.epics.map { Placed(team: team.team, item: $0) } }
    }

    /// Every ticket in no epic, team by team in the order the node gave.
    public static func withoutEpic(of answer: OrgTicketsAnswer) -> [Placed<Ticket>] {
        answer.teams.flatMap { team in team.withoutEpic.map { Placed(team: team.team, item: $0) } }
    }

    /// Whether an epic is finished: it is done itself and so is every child. One done with a child still open is not, so open work is never
    /// folded away.
    public static func isFinished(_ epic: TicketEpic) -> Bool {
        epic.ticket.status == .done && epic.children.allSatisfy { $0.status == .done }
    }

    /// The epics that still have work, and those that are finished, each in the order the node gave.
    public static func split(_ epics: [Placed<TicketEpic>]) -> (open: [Placed<TicketEpic>], finished: [Placed<TicketEpic>]) {
        (epics.filter { !isFinished($0.item) }, epics.filter { isFinished($0.item) })
    }

    /// How far an epic is: its children that are done, out of all of them.
    public static func progress(of epic: TicketEpic) -> (done: Int, total: Int) {
        (epic.children.filter { $0.status == .done }.count, epic.children.count)
    }

    /// Where a ticket's place in the order comes from.
    public static func source(of ticket: Ticket) -> PrioritySource {
        if ticket.priority != nil { return .own }
        return ticket.effectivePriority == nil ? .none : .epic
    }
}
