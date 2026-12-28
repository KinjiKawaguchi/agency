import AgencyAPI
import Foundation

extension UnitProject {
    /// The project as the target of a priority decision: a ticket of its own, in no project, so that the decision and its entry that clears the value are a task's.
    public var priorityTarget: UnitTask { UnitTask(key: key, team: team, teams: teams, ticket: epic.ticket, project: nil) }
}

/// What a project's detail says of it (`web/src/pages/org-chart/ui/tabs/tasks/ProjectDetail.tsx`): its reference and title, how far it is, the tasks of it, and its properties in the web's order.
public struct UnitProjectDetail: Equatable, Sendable {
    /// One line of the properties.
    public enum Property: Equatable, Sendable {
        case state(TicketStatus)
        case priority(TicketPriority?)
        case lead(String)
        case team(String)

        public var label: String {
            typealias W = Ja.UnitTasks.Detail
            return switch self {
            case .state: W.state
            case .priority: W.priority
            case .lead: W.lead
            case .team: W.team
            }
        }

        /// What the line says.
        public var words: String {
            switch self {
            case .state(let state): Ja.UnitTasks.state(state)
            case .priority(let priority): Ja.UnitTasks.priority(priority)
            case .lead(let words), .team(let words): words
            }
        }
    }

    public let ref: String
    public let title: String
    public let done: Int
    public let total: Int
    /// The tasks of the project, in the order the nodes gave.
    public let tasks: [UnitTask]
    public let properties: [Property]

    /// - Parameters:
    ///   - tasks: every task of the unit: those of the project are the ones listed.
    ///   - teamName: the name of the team that answers for the project, as the unit shows it.
    public init(project: UnitProject, tasks: [UnitTask], teamName: String) {
        let ticket = project.epic.ticket
        ref = ticket.ref
        title = UnitTaskItems.shortTitle(ticket.title)
        (done, total) = UnitTaskItems.progress(of: project)
        self.tasks = Self.tasks(of: project, in: tasks)
        properties = [.state(ticket.status), .priority(ticket.effectivePriority), .lead(ticket.assignee ?? Ja.UnitTasks.Row.unassigned), .team(teamName)]
    }

    /// The tasks that belong to the project (a task has the project of its parent epic).
    public static func tasks(of project: UnitProject, in tasks: [UnitTask]) -> [UnitTask] { tasks.filter { $0.project?.key == project.key } }

    /// The words under the bar: what is done and what is left.
    public var tally: String { Ja.UnitTasks.Detail.tally(JaFormat.integer(done), JaFormat.integer(total - done)) }

    /// Whether the detail of a project is still there after a new read.
    public enum Resolution: Equatable, Sendable {
        case shown(UnitProject)
        /// The project is gone from the board, and the answer that says so is whole for its team: back to where it was opened.
        case closed
    }

    /// The project as the last answer has it. A project that is not in it is gone only when the answer is whole for its team; while the team's read failed (`isWhole` false) the detail stays as it
    /// was, with the project as it was last read.
    public static func resolve(key: String, in projects: [UnitProject], lastRead: UnitProject, isWhole: Bool) -> Resolution {
        if let found = projects.first(where: { $0.key == key }) { return .shown(found) }
        return isWhole ? .closed : .shown(lastRead)
    }
}
