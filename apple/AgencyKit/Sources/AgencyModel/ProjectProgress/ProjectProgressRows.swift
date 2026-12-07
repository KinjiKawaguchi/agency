import AgencyAPI
import Foundation

/// One project of the unit with how far it moved, as the bars of the tasks tab draw it (`web/src/units/tabs/tasks/progress/progressModel.ts`). Nothing here counts progress: the node did.
public struct ProjectProgressRow: Equatable, Sendable, Identifiable {
    public let key: String
    public let team: String
    public let ref: String
    public let title: String
    /// One count for each window, the most recent first; `nil` when the project's team could not be read.
    public let counts: [Int]?
    public let total: Int
    /// How long ago the last item was, by the node's clock; `nil` when there was none in the windows or the team was not read.
    public let sinceSeconds: Int?
    /// Read, and nothing for `ProjectProgressRows.stalledHours` or more.
    public let isStalled: Bool
    /// The open pull requests of the project and its tasks.
    public let waiting: Int

    public var id: String { key }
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
        let moved = Dictionary(answer.projects.map { (UnitTaskItems.key(team: $0.team, ref: $0.project), $0) }, uniquingKeysWith: { first, _ in first })
        let rows = UnitTaskList.rows(of: projects).map { project -> ProjectProgressRow in
            let readBy = project.teams.filter { !unread.contains($0) }
            let found = readBy.lazy.compactMap { moved[UnitTaskItems.key(team: $0, ref: project.epic.ticket.rawRef)] }.first
            let isRead = !readBy.isEmpty
            // The zeros of a project the node does not list are the node's answer: it lists every project that moved.
            let counts: [Int]? = !isRead ? nil : (found?.counts ?? answer.windowHours.map { _ in 0 })
            let since = found.map { max(0, WireNumber.rounded(answer.generatedAt.date.timeIntervalSince($0.lastAt.date))) }
            return ProjectProgressRow(
                key: project.key, team: project.team, ref: project.epic.ticket.ref, title: UnitTaskItems.shortTitle(project.epic.ticket.title),
                counts: counts, total: WireNumber.sum(counts ?? []), sinceSeconds: since,
                isStalled: isRead && (since.map { $0 >= stalledHours * hourSeconds } ?? true), waiting: openPullRequests(of: project)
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

    /// The longest total of the rows, which every bar is drawn against so that lengths compare; at least 1, so that an empty bar has a scale.
    public static func scale(of rows: [ProjectProgressRow]) -> Int { max(1, rows.map(\.total).max() ?? 1) }

    /// Whether a row is in what was picked: it has items in the picked window, or it stalled. Everything is in when nothing is picked.
    public static func isIn(_ row: ProjectProgressRow, picked: ProjectProgressPick?) -> Bool {
        switch picked {
        case nil: true
        case .stalled?: row.isStalled
        case .window(let index)?: row.counts.map { $0.indices.contains(index) && $0[index] > 0 } ?? false
        }
    }

    /// What a picked window holds over the rows that were read: its items and the projects that have any. A row whose team was not read adds nothing.
    public static func windowSum(of rows: [ProjectProgressRow], index: Int) -> (items: Int, projects: Int) {
        let counted = rows.compactMap { $0.counts?.indices.contains(index) == true ? $0.counts?[index] : nil }
        return (WireNumber.sum(counted), counted.filter { $0 > 0 }.count)
    }

    /// The name of each window, the most recent first: the first is the last hour; the others are spans of hours before the answer, from the ends the node gave.
    public static func windowNames(_ windowHours: [Int]) -> [String] {
        windowHours.enumerated().map { index, end in
            let from = index == 0 ? 0 : windowHours[index - 1]
            return end == 1 ? Ja.ProjectProgress.Windows.lastHour : Ja.ProjectProgress.Windows.between(JaFormat.integer(from), JaFormat.integer(end))
        }
    }

    /// A span in the unit that reads best: minutes under an hour, hours under two days, days above; one decimal under ten, none above (`web/src/evaluation/formatDuration.ts`).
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
