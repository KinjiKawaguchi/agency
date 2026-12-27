import AgencyAPI
import Foundation

/// The tasks one member holds (`web/src/pages/org-chart/ui/person/heldBy.ts`): a ticket is theirs when its assignee is the name its team's runtime gives them (`names`, a team's key `org/team` to that
/// name), which is the node's join and not a match on labels. A team that does not name them has no task of theirs counted, and a team the member is named in that the answer lacks is
/// `unread`.
public struct HeldTasks: Equatable, Sendable {
    /// The states a member's tasks are listed in, in this order. Every other state is not held in the sense of the page: the backlog is only counted.
    static let heldStates: [TicketStatus] = [.inProgress, .release, .next]

    /// The tasks of one project, or of no project, in the order the nodes gave them with the state order within.
    public struct Group: Equatable, Sendable {
        public let project: ProjectRef?
        public let tasks: [UnitTask]
    }

    /// The tasks they hold in the backlog on one team's board, with the name that team gives them: only counted here, the list of them is the tasks tab's.
    public struct Backlog: Equatable, Sendable {
        public let team: String
        public let name: String
        public let count: Int
    }

    public let groups: [Group]
    public let backlog: [Backlog]
    /// The ids of the teams the member is named in that the answer does not give: what they hold there is not known.
    public let unread: [String]

    public init(groups: [Group], backlog: [Backlog], unread: [String]) {
        self.groups = groups
        self.backlog = backlog
        self.unread = unread
    }

    /// How many tasks the groups list.
    public var count: Int { WireNumber.sum(groups.map(\.tasks.count)) }

    public static func of(_ answer: OrgTicketsAnswer, names: [String: String]) -> HeldTasks {
        let tasks = UnitTaskItems.items(of: answer.teams).tasks
        let held = tasks.filter { task in task.ticket.assignee != nil && task.ticket.assignee == names[TeamReader.key(org: answer.org, team: task.team)] }
        var order: [String] = []
        var grouped: [String: Group] = [:]
        for task in held where heldStates.contains(task.ticket.status) {
            let key = task.project?.key ?? ""
            if grouped[key] == nil { order.append(key) }
            let before = grouped[key]?.tasks ?? []
            grouped[key] = Group(project: task.project, tasks: (before + [task]).enumerated().sorted { rank($0.element, $0.offset) < rank($1.element, $1.offset) }.map(\.element))
        }
        // A project's tasks come first in the order the nodes gave the projects; the tasks in no project come last.
        let groups = order.compactMap { grouped[$0] }
        let ordered = groups.filter { $0.project != nil } + groups.filter { $0.project == nil }
        let answered = Set(answer.teams.map(\.team))
        let prefix = answer.org + "/"
        let unread = names.keys.sorted().compactMap { key -> String? in
            guard key.hasPrefix(prefix), !answered.contains(String(key.dropFirst(prefix.count))) else { return nil }
            return String(key.dropFirst(prefix.count))
        }
        let backlog = answer.teams.compactMap { team -> Backlog? in
            guard let name = names[TeamReader.key(org: answer.org, team: team.team)] else { return nil }
            let count = held.filter { $0.team == team.team && $0.ticket.status == .backlog }.count
            return count == 0 ? nil : Backlog(team: team.team, name: name, count: count)
        }
        return HeldTasks(groups: ordered, backlog: backlog, unread: unread)
    }

    /// The place of a task in its group: its state first, and where the node gave it among those of the same state.
    private static func rank(_ task: UnitTask, _ position: Int) -> (Int, Int) { (heldStates.firstIndex(of: task.ticket.status) ?? heldStates.count, position) }
}

/// How the teams of an org name one member: still being read (a team of the org has not answered, so the member may be named there), or known, with the names the teams that were read give and the
/// teams whose view could not be read, which may name the member too (`web/src/pages/org-chart/ui/person/agentNames.ts`).
public enum MemberNames: Equatable, Sendable {
    case loading
    case known(names: [String: String], unread: [String])

    public static func of(_ page: MemberPage, reads: [TeamReadState]) -> MemberNames {
        if reads.contains(where: { $0.read == .loading }) { return .loading }
        return .known(names: page.names, unread: reads.filter { $0.read == .failed }.map(\.team.label))
    }
}
