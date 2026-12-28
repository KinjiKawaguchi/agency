import AgencyAPI
import AgencyProtocol
import Foundation

/// Asking for a new task from the unit page's head (`web/src/pages/org-chart/ui/tabs/tasks/taskModel.ts` `creatableOf`, `createTicket.ts`): where a ticket can be made, what its title may be, and the
/// priorities it may be given. The place of a ticket is always one the team's runtime gave (`createWith`); nothing here derives one.
public enum NewTask {
    /// A place a ticket can be made at: the team's own (no project), or one of its projects (an epic).
    public struct Place: Equatable, Hashable, Sendable {
        /// The `createWith` the runtime gave: the envelope's target.
        public let target: String
        /// The project the ticket goes under; `nil` for the team's own place, which says 「プロジェクトなし」.
        public let project: String?

        public init(target: String, project: String? = nil) {
            self.target = target
            self.project = project
        }
    }

    /// A team of the unit that gave at least one place.
    public struct Team: Equatable, Hashable, Sendable, Identifiable {
        public let team: String
        public let places: [Place]
        public var id: String { team }

        public init(team: String, places: [Place]) {
            self.team = team
            self.places = places
        }
    }

    /// The teams of the unit that a ticket can be made for, and where: a team's own place first (a ticket in no project), then each of its projects that gave one. A team that gave none is
    /// not offered, and neither is a place that is no target of an envelope: a place is never made up, and never one that could not be signed.
    public static func teams(of tickets: [TeamTickets]) -> [Team] {
        tickets.compactMap { team in
            let own = team.createWith.map { [Place(target: $0)] } ?? []
            let projects = team.epics.compactMap { epic in epic.createWith.map { Place(target: $0, project: UnitTaskItems.shortTitle(epic.ticket.title)) } }
            let places = (own + projects).filter { DecisionEnvelope.isTarget($0.target) }
            return places.isEmpty ? nil : Team(team: team.team, places: places)
        }
    }

    /// The teams of `unit` and of the units under it that a ticket can be made for, from the owner's read of the org's tickets.
    public static func teams(ofUnit unit: String, in tree: UnitTree, answer: OrgTicketsAnswer) -> [Team] {
        teams(of: UnitTasksScope.tasks(of: answer, teams: UnitTasksScope.teams(of: unit, in: tree)).teams)
    }

    /// What came of asking: the request is kept on the device (the node is told from the outbox, and the sheet goes), the owner cancelled the confirmation (nothing is said and what was
    /// typed stays), or it could not be kept and why (what was typed stays).
    public enum Outcome: Equatable, Sendable {
        case kept
        case cancelled
        case failed(String)
    }

    /// The longest title the node takes, in characters, counted once trimmed.
    public static let titleMost = DecisionEnvelope.maxTicketTitleLength

    /// Why a title cannot be sent: none is written, it is longer than the node takes, or it holds a line break or a character that hides or reorders text.
    public enum TitleProblem: Equatable, Sendable {
        case empty, long, hidden
    }

    /// The title as it is sent: trimmed, as the node trims it.
    public static func title(of typed: String) -> String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// How many characters the title has once trimmed, as the node counts them (Unicode scalars).
    public static func length(of typed: String) -> Int { title(of: typed).unicodeScalars.count }

    public static func problem(of typed: String) -> TitleProblem? {
        let title = title(of: typed)
        if title.isEmpty { return .empty }
        if title.unicodeScalars.count > titleMost { return .long }
        return NodeLabel.hasHidden(title) ? .hidden : nil
    }

    /// The priorities a new ticket may be given, highest first: the five words; no priority is the absence of a choice, and `none` is no choice here.
    public static let priorities: [TicketPriority] = [.highest, .high, .medium, .low, .deferred]
}
