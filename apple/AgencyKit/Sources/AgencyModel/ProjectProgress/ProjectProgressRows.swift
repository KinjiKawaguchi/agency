import AgencyAPI
import Foundation

/// One project of the unit with how far it moved, as the bars of the tasks tab draw it (`web/src/pages/org-chart/ui/tabs/tasks/progress/progressModel.ts`). Nothing here counts progress: the node did.
public struct ProjectProgressRow: Equatable, Sendable, Identifiable {
    public let key: String
    public let team: String
    public let ref: String
    public let title: String
    /// Whether the node's progress of the project's team was read; a team that was not read has no last move and no split of its done tasks.
    public let isRead: Bool
    /// How long ago the last item was, by the node's clock; `nil` when there was none in the windows or the team was not read.
    public let sinceSeconds: Int?
    /// Read, and nothing for `ProjectProgressRows.stalledHours` or more.
    public let isStalled: Bool
    /// The open pull requests of the project and its tasks.
    public let waiting: Int
    /// The project's tasks as the one bar: all of them, the done ones, and when each became done.
    public let bar: ProjectTaskBar

    public var id: String { key }
}

/// A project's tasks as the parts of its one bar: the frame is all of them, the done ones fill it from the left. `byWindow` is the done tasks that became done in each window, the most recent
/// first, held to `done`; `nil` when the node gave none (a team not read, or a node that does not list `projectDoneWindows`), which is not zeros. `before` is the done tasks that became done before
/// the windows (gray), and every done task when there is no split.
public struct ProjectTaskBar: Equatable, Sendable {
    public let whole: Int
    public let done: Int
    public let byWindow: [Int]?
    public let before: Int

    /// The node's counts and the tickets are read at different times, so the counts are taken from the most recent window back and held to the tasks the tickets say are done: a count above them draws as
    /// all of the done tasks, and the rest of the done tasks are the ones before the windows.
    public init(done: Int, whole: Int, doneCounts: [Int]?) {
        self.whole = whole
        self.done = done
        guard let doneCounts else {
            byWindow = nil
            before = done
            return
        }
        var left = done
        byWindow = doneCounts.map { counted in
            let taken = min(counted, left)
            left -= taken
            return taken
        }
        before = left
    }
}

/// One part of a project's bar, from the left: the done tasks of before the windows, all the done tasks when the node gave no split, or the tasks done in one window.
public enum ProjectBarPart: Equatable, Sendable {
    case before(tasks: Int)
    case unsplit(tasks: Int)
    case window(index: Int, tasks: Int)

    public var tasks: Int {
        switch self {
        case .before(let tasks), .unsplit(let tasks), .window(_, let tasks): tasks
        }
    }
}

/// What the owner picked on the bars: one window, or the projects that stalled.
public enum ProjectProgressPick: Equatable, Sendable {
    case window(Int)
    case stalled
}

public enum ProjectProgressRows {
    /// How long a project may go without a progress item before its row says so. The node gives the windows but not this: it is the client's, as on the web.
    public static let stalledHours = 3
    private static let hourSeconds = 3_600

    /// The rows, in the order the owner reads them: the projects that moved, the most recent first, then the others in the order of `projects` (the list's own: state, then priority).
    /// A project the answer does not list had no item in any window: the node lists only the ones that did. A project that several teams list is one row: it is read when any of those teams
    /// was, and it has the counts of the first of them, in the unit's order, whose answer lists it.
    public static func rows(of projects: [UnitProject], answer: ProjectsProgress) -> [ProjectProgressRow] {
        let unread = Set(answer.unavailable.map(\.team))
        let isSplit = answer.projects.allSatisfy { $0.doneCounts != nil }
        let moved = Dictionary(answer.projects.map { (UnitTaskItems.key(team: $0.team, ref: $0.project), $0) }, uniquingKeysWith: { first, _ in first })
        let rows = UnitTaskList.rows(of: projects).map { project -> ProjectProgressRow in
            let readBy = project.teams.filter { !unread.contains($0) }
            let found = readBy.lazy.compactMap { moved[UnitTaskItems.key(team: $0, ref: project.epic.ticket.rawRef)] }.first
            let isRead = !readBy.isEmpty
            // A node that does not list `projectDoneWindows` gives no tasks done by window for any project: then no row has a split, since a 0 for a project it does not list would be a guess. The zeros of a
            // project the node does not list are the node's answer: it lists every project that moved, so none of its tasks became done in a window.
            let doneCounts: [Int]? = !isRead || !isSplit ? nil : (found?.doneCounts ?? answer.windowHours.map { _ in 0 })
            let progress = UnitTaskItems.progress(of: project)
            let since = found.map { max(0, WireNumber.rounded(answer.generatedAt.date.timeIntervalSince($0.lastAt.date))) }
            return ProjectProgressRow(
                key: project.key, team: project.team, ref: project.epic.ticket.ref, title: UnitTaskItems.shortTitle(project.epic.ticket.title),
                isRead: isRead, sinceSeconds: since,
                isStalled: isRead && (since.map { $0 >= stalledHours * hourSeconds } ?? true), waiting: openPullRequests(of: project),
                bar: ProjectTaskBar(done: progress.done, whole: progress.total, doneCounts: doneCounts)
            )
        }
        // Sorted by how long ago the last item was; rows that did not move keep the list's order.
        return rows.enumerated().sorted { first, second in
            let (one, other) = (first.element.sinceSeconds ?? Int.max, second.element.sinceSeconds ?? Int.max)
            return one == other ? first.offset < second.offset : one < other
        }.map(\.element)
    }

    private static func openPullRequests(of project: UnitProject) -> Int {
        let tickets = [project.epic.ticket] + project.epic.children
        return Set(tickets.flatMap(\.pullRequests).map { "\($0.repo)#\($0.number)" }).count
    }

    /// The parts of a project's bar, from the left: the done tasks of before the windows (gray; all the done tasks, striped, when there is no split), then one part for each window that has
    /// tasks done in it, the oldest first. A part with no task is not one.
    public static func parts(of bar: ProjectTaskBar) -> [ProjectBarPart] {
        guard let byWindow = bar.byWindow else { return bar.before > 0 ? [.unsplit(tasks: bar.before)] : [] }
        let windows = byWindow.enumerated().reversed().filter { $0.element > 0 }.map { ProjectBarPart.window(index: $0.offset, tasks: $0.element) }
        return (bar.before > 0 ? [.before(tasks: bar.before)] : []) + windows
    }

    /// What a screen reader says of a project's bar: how many of its tasks are done and, when the node split them by window, how many of those in the last 24 hours.
    public static func barLabel(of row: ProjectProgressRow) -> String {
        let bar = row.bar
        guard let byWindow = bar.byWindow else { return Ja.ProjectProgress.doneOf(row.title, JaFormat.integer(bar.done), JaFormat.integer(bar.whole)) }
        return Ja.ProjectProgress.tasksOf(row.title, JaFormat.integer(bar.done), JaFormat.integer(bar.whole), JaFormat.integer(WireNumber.sum(byWindow)))
    }

    /// The short caption of the bar: how many tasks are done of all of them.
    public static func caption(of bar: ProjectTaskBar) -> String { Ja.ProjectProgress.tasksCaption(JaFormat.integer(bar.done), JaFormat.integer(bar.whole)) }

    /// Whether a row is in what was picked: it has tasks done in the picked window, or it stalled. Everything is in when nothing is picked. A row with no split has no tasks done by window.
    public static func isIn(_ row: ProjectProgressRow, picked: ProjectProgressPick?) -> Bool {
        switch picked {
        case nil: true
        case .stalled?: row.isStalled
        case .window(let index)?: row.bar.byWindow.map { $0.indices.contains(index) && $0[index] > 0 } ?? false
        }
    }

    /// What a picked window holds over the rows: the tasks done in it and the projects that have any. A row with no split adds nothing.
    public static func windowSum(of rows: [ProjectProgressRow], index: Int) -> (tasks: Int, projects: Int) {
        let counted = rows.compactMap { $0.bar.byWindow?.indices.contains(index) == true ? $0.bar.byWindow?[index] : nil }
        return (WireNumber.sum(counted), counted.filter { $0 > 0 }.count)
    }

    /// The name of each window, the most recent first: the first is the last hour; the others are spans of hours before the answer, from the ends the node gave.
    public static func windowNames(_ windowHours: [Int]) -> [String] {
        windowHours.enumerated().map { index, end in
            let from = index == 0 ? 0 : windowHours[index - 1]
            return end == 1 ? Ja.ProjectProgress.Windows.lastHour : Ja.ProjectProgress.Windows.between(JaFormat.integer(from), JaFormat.integer(end))
        }
    }

    /// A span in the unit that reads best: minutes under an hour, hours under two days, days above; one decimal under ten, none above (`web/src/pages/org-chart/model/trends/formatDuration.ts`).
    public static func duration(seconds: Int) -> String {
        if seconds < hourSeconds { return Ja.ProjectProgress.minutes(JaFormat.integer(WireNumber.rounded(Double(seconds) / 60))) }
        if seconds < 2 * 24 * hourSeconds { return Ja.ProjectProgress.hours(tidy(Double(seconds) / Double(hourSeconds))) }
        return Ja.ProjectProgress.days(tidy(Double(seconds) / Double(24 * hourSeconds)))
    }

    private static func tidy(_ value: Double) -> String {
        if value >= 10 { return JaFormat.integer(WireNumber.rounded(value)) }
        let tenths = WireNumber.rounded(value * 10)
        return tenths % 10 == 0 ? JaFormat.integer(tenths / 10) : "\(tenths / 10).\(tenths % 10)"
    }
}
