#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// A small label on a row: the project, the team, an open pull request, who holds it. Round like a control, one line, as wide as its words, and cut at its end when the row is narrower.
struct TaskTag: View {
    let text: String

    var body: some View {
        Text(text)
            .font(.caption)
            .lineLimit(1)
            .truncationMode(.tail)
            .padding(.horizontal, 6)
            .padding(.vertical, 1)
            .foregroundStyle(.secondary)
            .overlay(Theme.controlCorner.stroke(Theme.hairline, lineWidth: 1))
    }
}

/// One task: its priority, its reference and state, its title, and the tags. On a narrow screen the title has the line to itself.
struct TaskRow: View {
    let task: UnitTask
    /// The name of the unit the task's team runs, when the tasks come from more than one team; `nil` draws no team tag, which would say the same on every row.
    let teamName: String?

    private var tags: some View {
        FlowLine(spacing: 6) {
            if let project = task.project { TaskTag(text: project.title) }
            if let teamName { TaskTag(text: Ja.UnitTasks.Row.team(teamName)) }
            ForEach(task.ticket.pullRequests, id: \.number) { TaskTag(text: Ja.UnitTasks.Row.pullRequest($0.number)) }
            TaskTag(text: task.assigneeWords)
        }
    }

    private var lead: some View {
        HStack(spacing: 8) {
            PriorityIcon(priority: task.ticket.effectivePriority)
            Text(task.ticket.ref).font(.caption.monospaced()).foregroundStyle(.secondary).lineLimit(1)
            StateIcon(state: task.ticket.status)
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            lead
            Text(task.ticket.title).font(.subheadline).fixedSize(horizontal: false, vertical: true)
            tags
        }
        .padding(.vertical, 8)
        .padding(.horizontal, Theme.rowInset)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .opensTask(task)
    }
}

/// The tasks of one state: its head folds it, its rows come `UnitTaskItems.page` at a time.
struct TaskGroupView: View {
    let group: StateGroup
    let teamName: ((String) -> String)?
    @State private var isOpen: Bool
    @State private var asked = UnitTaskItems.page

    init(group: StateGroup, teamName: ((String) -> String)?) {
        self.group = group
        self.teamName = teamName
        // The finished tasks start folded: what is still to do comes first.
        _isOpen = State(initialValue: group.state != .done)
    }

    var body: some View {
        let page = UnitTaskItems.page(total: group.tasks.count, shown: asked)
        VStack(alignment: .leading, spacing: 0) {
            Theme.hairline.frame(height: 1)
            Button { isOpen.toggle() } label: {
                HStack(spacing: 8) {
                    FoldChevron(isOpen: isOpen).foregroundStyle(.secondary).frame(width: 16)
                    StateIcon(state: group.state, isDecorative: true)
                    Text(Ja.UnitTasks.Group.fold(Ja.UnitTasks.state(group.state), JaFormat.integer(group.tasks.count))).font(.subheadline.weight(.semibold))
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 44)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(.isHeader)
            .accessibilityLabel(Ja.UnitTasks.list(Ja.UnitTasks.state(group.state)))
            .accessibilityValue(Ja.UnitTasks.Group.fold(Ja.UnitTasks.state(group.state), JaFormat.integer(group.tasks.count)))
            if isOpen {
                ForEach(Array(group.tasks.prefix(page.visible).enumerated()), id: \.element.key) { index, task in
                    if index > 0 { Theme.hairline.frame(height: 1) }
                    TaskRow(task: task, teamName: teamName?(task.nearestTeam))
                }
                if page.rest > 0 {
                    Button(Ja.UnitTasks.Group.more(JaFormat.integer(page.next))) { asked += UnitTaskItems.page }
                        .font(.subheadline)
                        .frame(minHeight: 44)
                        .padding(.leading, Theme.rowInset + 24)
                }
            }
        }
    }
}

/// The projects of the unit by state and then priority, each with how many of its tasks are done, as a bar that shows its whole.
struct ProjectListView: View {
    let projects: [UnitProject]
    let teamName: ((String) -> String)?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(UnitTaskList.rows(of: projects)) { project in
                Theme.hairline.frame(height: 1)
                ProjectRow(project: project, teamName: teamName?(project.nearestTeam))
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.ProjectHeads.project)
    }
}

private struct ProjectRow: View {
    let project: UnitProject
    let teamName: String?

    var body: some View {
        let title = UnitTaskItems.shortTitle(project.epic.ticket.title)
        let (done, total) = UnitTaskItems.progress(of: project)
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                StateIcon(state: project.epic.ticket.status)
                Text(title).font(.subheadline.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
            }
            FlowLine(spacing: 6) {
                PriorityIcon(priority: project.epic.ticket.effectivePriority)
                TaskTag(text: project.epic.ticket.assignee ?? Ja.UnitTasks.Row.unassigned)
                if let teamName { TaskTag(text: Ja.UnitTasks.Row.team(teamName)) }
            }
            GaugeBar(
                fraction: total == 0 ? 0 : Double(done) / Double(total), end: Ja.UnitTasks.progress(JaFormat.integer(done), JaFormat.integer(total)),
                spoken: Ja.UnitTasks.progressOf(title) + " " + Ja.UnitTasks.progress(JaFormat.integer(done), JaFormat.integer(total))
            )
        }
        .padding(.vertical, 8)
        .padding(.horizontal, Theme.rowInset)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .opensProject(project)
    }
}
#endif
