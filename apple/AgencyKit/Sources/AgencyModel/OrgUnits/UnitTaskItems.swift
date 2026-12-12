import AgencyAPI
import Foundation

/// The project a task belongs to, as a task names it.
public struct ProjectRef: Equatable, Sendable {
    public let key: String
    public let title: String
}

/// A task of the unit: a ticket that is no project, with the teams that answered for it and the project it belongs to, if any.
public struct UnitTask: Equatable, Sendable, Identifiable {
    /// Unique in the tab: the first team that lists it and the reference.
    public let key: String
    /// The first team of the unit that lists it: the one whose answer the row draws.
    public let team: String
    /// Every team of the unit that lists it, in the unit's order: more than one when teams read one board.
    public let teams: [String]
    public let ticket: Ticket
    public let project: ProjectRef?

    public var id: String { key }

    init(key: String, team: String, teams: [String]? = nil, ticket: Ticket, project: ProjectRef?) {
        self.key = key
        self.team = team
        self.teams = teams ?? [team]
        self.ticket = ticket
        self.project = project
    }

    /// The team a row names: the last of those that list the task, the one nearest it (a team under the unit reads a part of the board that the unit's own team may read whole).
    public var nearestTeam: String { teams.last ?? team }

    func listed(by other: String) -> UnitTask {
        teams.contains(other) ? self : UnitTask(key: key, team: team, teams: teams + [other], ticket: ticket, project: project)
    }
}

/// A project of the unit: an epic, with the first team that lists it and every team that does.
public struct UnitProject: Equatable, Sendable, Identifiable {
    public let key: String
    public let team: String
    /// Every team of the unit that lists it, in the unit's order.
    public let teams: [String]
    /// The epic as the first team answered it.
    public let epic: TicketEpic

    public var id: String { key }

    init(key: String, team: String, teams: [String]? = nil, epic: TicketEpic) {
        self.key = key
        self.team = team
        self.teams = teams ?? [team]
        self.epic = epic
    }

    /// The team a row names: the last of those that list the project (see `UnitTask.nearestTeam`).
    public var nearestTeam: String { teams.last ?? team }

    /// Whether the projects list has it. A project whose tasks are all done (n of n, with at least one task) is finished and is not in the list: this is the one rule of what the list leaves out, and
    /// every list of projects (its count, its names, its rows, its bars) comes from `UnitTaskList.listed`, so that no list has a finished project by anyone's care.
    public var isListed: Bool { epic.children.isEmpty || epic.children.contains { $0.status != .done } }

    func listed(by other: String) -> UnitProject {
        teams.contains(other) ? self : UnitProject(key: key, team: team, teams: teams + [other], epic: epic)
    }
}

/// The tasks and projects of a unit, as the teams' answers have them (`web/src/units/tabs/tasks/taskModel.ts`). The node gave each ticket its status and its effective priority; nothing
/// here works out either: it groups, filters and pages.
public enum UnitTaskItems {
    /// How many rows of a group show at once, and how many each "more" adds.
    public static let page = 50

    /// The states a task is grouped by, in the order the tab lists them: what is being worked on first, what is finished last.
    public static let stateOrder: [TicketStatus] = [.inProgress, .release, .next, .backlog, .done, .unknown]

    public static func key(team: String, ref: String) -> String { "\(team)/\(ref)" }

    /// The node each team of the chart runs on (`units[].team.node`); a team the chart gives no node is not in it.
    public static func nodes(of chart: OrgChartAnswer) -> [String: String] {
        Dictionary(chart.units.compactMap { unit in unit.team.map { (unit.id, $0.node) } }, uniquingKeysWith: { first, _ in first })
    }

    /// What makes two references one item. A reference is the runtime's own string (`app#12`, a repository without its owner), so the same string from teams on two nodes can name two items;
    /// teams on one node read that node's boards, where a string names one. So two references are one item when the strings are equal and their teams run on the same node, and a team whose
    /// node is not known shares its items with no other team.
    private static func item(team: String, ref: String, nodes: [String: String]) -> String {
        guard let node = nodes[team] else { return "team\u{0}\(team)\u{0}\(ref)" }
        return "node\u{0}\(node)\u{0}\(ref)"
    }

    private static func refs(of team: TeamTickets) -> [String] {
        team.epics.flatMap { [$0.ticket.rawRef] + $0.children.map(\.rawRef) } + team.withoutEpic.map(\.rawRef)
    }

    /// The key of each team's reference: that of the first team, in the given order, that lists the same item, so that every team's copy of an item has one key.
    public static func keys(of teams: [TeamTickets], nodes: [String: String]) -> (_ team: String, _ ref: String) -> String {
        var first: [String: String] = [:]
        for team in teams {
            for ref in refs(of: team) {
                let one = item(team: team.team, ref: ref, nodes: nodes)
                if first[one] == nil { first[one] = key(team: team.team, ref: ref) }
            }
        }
        let firsts = first
        return { team, ref in firsts[item(team: team, ref: ref, nodes: nodes)] ?? key(team: team, ref: ref) }
    }

    /// The tasks of the teams (the children of each project, then the tickets in no project) and the projects, each once and in the order the nodes first gave it: an item that several teams list
    /// is one row that names them all and draws the first team's answer.
    public static func items(of teams: [TeamTickets], nodes: [String: String] = [:]) -> (tasks: [UnitTask], projects: [UnitProject]) {
        let keyFor = keys(of: teams, nodes: nodes)
        var tasks: [UnitTask] = []
        var projects: [UnitProject] = []
        var taskAt: [String: Int] = [:]
        var projectAt: [String: Int] = [:]
        func add(_ ticket: Ticket, of team: String, in project: ProjectRef?) {
            let key = keyFor(team, ticket.rawRef)
            if let index = taskAt[key] {
                tasks[index] = tasks[index].listed(by: team)
            } else {
                taskAt[key] = tasks.count
                tasks.append(UnitTask(key: key, team: team, ticket: ticket, project: project))
            }
        }
        for team in teams {
            for epic in team.epics {
                let key = keyFor(team.team, epic.ticket.rawRef)
                if let index = projectAt[key] {
                    projects[index] = projects[index].listed(by: team.team)
                } else {
                    projectAt[key] = projects.count
                    projects.append(UnitProject(key: key, team: team.team, epic: epic))
                }
                let first = projects[projectAt[key] ?? 0].epic
                let reference = ProjectRef(key: key, title: shortTitle(first.ticket.title))
                for child in epic.children { add(child, of: team.team, in: reference) }
            }
            for ticket in team.withoutEpic { add(ticket, of: team.team, in: nil) }
        }
        return (tasks, projects)
    }

    /// The key of the task that `key` names: an address names a task by `key(team:ref:)` of the team it asks for, which may be any team that lists it; `key` itself when no task is it.
    public static func taskKey(in tasks: [UnitTask], key: String) -> String {
        tasks.first { task in task.key == key || task.teams.contains { Self.key(team: $0, ref: task.ticket.rawRef) == key } }?.key ?? key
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
