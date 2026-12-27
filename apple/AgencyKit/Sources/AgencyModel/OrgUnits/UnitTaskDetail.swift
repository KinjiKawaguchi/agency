import AgencyAPI
import Foundation

extension UnitTask {
    /// Who holds the task, as every place that draws it says it (the list, the board and the detail): the board's own word when nobody does, which is the node's answer, since a ticket
    /// that nobody holds has no assignee.
    public var assigneeWords: String { ticket.assignee ?? Ja.UnitTasks.Row.unassigned }
}

/// What a task's detail says of it (`web/src/pages/org-chart/ui/tabs/tasks/TaskDetail.tsx`): its reference and title, and the properties the board gives of it, in the web's order. The text of the issue
/// is on the board and the node does not give it; what happened to the task lately is another slice.
public struct UnitTaskDetail: Equatable, Sendable {
    /// One line of the properties. A line the node gave nothing for is not there (the points), or says what the absence is: nobody holds it, it is in no project, it has no priority.
    public enum Property: Equatable, Sendable {
        case state(TicketStatus)
        /// `fromProject`: the task has no priority of its own and its project's is what counts.
        case priority(TicketPriority?, fromProject: Bool)
        case assignee(String)
        /// The project's title as the tab shows it, or none.
        case project(String?)
        case team(String)
        case points(Int)
        /// How many of its pull requests are open: the node gives only those.
        case pullRequests(Int)

        public var label: String {
            typealias W = Ja.UnitTasks.Detail
            return switch self {
            case .state: W.state
            case .priority: W.priority
            case .assignee: W.assignee
            case .project: W.project
            case .team: W.team
            case .points: W.points
            case .pullRequests: W.pullRequests
            }
        }

        /// What the line says.
        public var words: String {
            typealias W = Ja.UnitTasks.Detail
            return switch self {
            case .state(let state): Ja.UnitTasks.state(state)
            case .priority(let priority, _): Ja.UnitTasks.priority(priority)
            case .assignee(let words): words
            case .project(let title): title ?? W.none
            case .team(let name): name
            case .points(let points): String(points)
            case .pullRequests(let count): count == 0 ? W.noPullRequests : W.openPullRequests(JaFormat.integer(count))
            }
        }

        /// The small line under the priority when it is the project's that counts.
        public var note: String? {
            guard case .priority(let priority, true) = self else { return nil }
            return Ja.UnitTasks.Detail.effectiveFromProject(Ja.UnitTasks.priority(priority))
        }
    }

    public let ref: String
    public let title: String
    public let properties: [Property]

    /// - Parameter teamName: the name of the team that answers for the task, as the unit shows it.
    public init(task: UnitTask, teamName: String) {
        let ticket = task.ticket
        ref = ticket.ref
        title = ticket.title
        properties = [
            .state(ticket.status),
            .priority(ticket.effectivePriority, fromProject: TicketsOrder.source(of: ticket) == .epic),
            .assignee(task.assigneeWords),
            .project(task.project?.title),
            .team(teamName),
        ] + (ticket.points.map { [.points($0)] } ?? []) + [.pullRequests(ticket.pullRequests.count)]
    }

    /// Whether the detail of a task is still there after a new read.
    public enum Resolution: Equatable, Sendable {
        case shown(UnitTask)
        /// The task is gone from the board, and the answer that says so is whole for its team: back to where it was opened.
        case closed
    }

    /// The task as the last answer has it. A task that is not in it is gone only when the answer is whole for its team; while the team's read failed (`isWhole` false) the detail stays as it
    /// was, with the task as it was last read, since an answer that did not come says nothing of the task.
    public static func resolve(key: String, in tasks: [UnitTask], lastRead: UnitTask?, isWhole: Bool) -> Resolution {
        let current = UnitTaskItems.taskKey(in: tasks, key: key)
        if let found = tasks.first(where: { $0.key == current }) { return .shown(found) }
        guard !isWhole, let lastRead else { return .closed }
        return .shown(lastRead)
    }
}
