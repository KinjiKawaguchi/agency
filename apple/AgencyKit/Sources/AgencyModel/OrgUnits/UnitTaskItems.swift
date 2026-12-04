import AgencyAPI
import Foundation

/// The project a task belongs to, as a task names it.
public struct ProjectRef: Equatable, Sendable {
    public let key: String
    public let title: String
}

/// A task of the unit: a ticket that is no project, with the team that answered for it and the project it belongs to, if any.
public struct UnitTask: Equatable, Sendable, Identifiable {
    /// Unique in the tab: the team and the reference.
    public let key: String
    public let team: String
    public let ticket: Ticket
    public let project: ProjectRef?

    public var id: String { key }
}

/// A project of the unit: an epic, with its team.
public struct UnitProject: Equatable, Sendable, Identifiable {
    public let key: String
    public let team: String
    public let epic: TicketEpic

    public var id: String { key }
}

/// The tasks and projects of a unit, as the teams' answers have them (`web/src/units/tabs/tasks/taskModel.ts`). The node gave each ticket its status and its effective priority; nothing
/// here works out either: it groups, filters and pages.
public enum UnitTaskItems {
    /// How many rows of a group show at once, and how many each "more" adds.
    public static let page = 50

    /// The states a task is grouped by, in the order the tab lists them: what is being worked on first, what is finished last.
    public static let stateOrder: [TicketStatus] = [.inProgress, .release, .next, .backlog, .done, .unknown]

    public static func key(team: String, ref: String) -> String { "\(team)/\(ref)" }

    /// The tasks of the teams (the children of each project, then the tickets in no project) and the projects, each in the order the nodes gave.
    public static func items(of teams: [TeamTickets]) -> (tasks: [UnitTask], projects: [UnitProject]) {
        var tasks: [UnitTask] = []
        var projects: [UnitProject] = []
        for team in teams {
            for epic in team.epics {
                let key = key(team: team.team, ref: epic.ticket.rawRef)
                let reference = ProjectRef(key: key, title: shortTitle(epic.ticket.title))
                projects.append(UnitProject(key: key, team: team.team, epic: epic))
                tasks += epic.children.map { UnitTask(key: Self.key(team: team.team, ref: $0.rawRef), team: team.team, ticket: $0, project: reference) }
            }
            tasks += team.withoutEpic.map { UnitTask(key: key(team: team.team, ref: $0.rawRef), team: team.team, ticket: $0, project: nil) }
        }
        return (tasks, projects)
    }

    /// A title without the words a board puts in front of one: "Epic: " and a conventional commit's "feat(x): ".
    public static func shortTitle(_ title: String) -> String {
        title.replacing(/^[Ee][Pp][Ii][Cc]:\s*/, with: "").replacing(/^[a-z]+(\([^)]*\))?!?:\s+/, with: "")
    }

    /// The level a task is ordered by: 4 for the highest down to 1 for the low one; deferred is 0, and none and a word this app does not know are below it.
    public static func level(of priority: TicketPriority?) -> Int {
        switch priority {
        case .highest: 4
        case .high: 3
        case .medium: 2
        case .low: 1
        case .deferred: 0
        case .unknown, nil: -1
        }
    }

    /// How many rows of a group show when `shown` have been asked for, how many are left, and how many the next ask adds.
    public static func page(total: Int, shown: Int) -> (visible: Int, rest: Int, next: Int) {
        let visible = min(total, shown)
        let rest = total - visible
        return (visible, rest, min(page, rest))
    }

    /// The count on the "tasks" switch: the tasks of the unit that are not done, whatever the filters.
    public static func openCount(_ tasks: [UnitTask]) -> Int { tasks.filter { $0.ticket.status != .done }.count }

    /// How far a project is: its tasks that are done, out of all of them.
    public static func progress(of project: UnitProject) -> (done: Int, total: Int) { TicketsOrder.progress(of: project.epic) }
}
