#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What opens a project from a row of the project list or a bar of its progress: the one that is open (kept after the way back, marked) and the call that opens one by its key. A row outside the tab has none, and is not pressed.
/// The call is made from a button's action, on the main actor, and never kept elsewhere: the value is passed through the environment of one view tree.
struct ProjectOpening: Equatable, @unchecked Sendable {
    var selected: String?
    var open: ((String) -> Void)?

    static let none = ProjectOpening()

    static func == (left: ProjectOpening, right: ProjectOpening) -> Bool { left.selected == right.selected }
}

private struct ProjectOpeningKey: EnvironmentKey { static let defaultValue = ProjectOpening.none }

extension EnvironmentValues {
    var projectOpening: ProjectOpening {
        get { self[ProjectOpeningKey.self] }
        set { self[ProjectOpeningKey.self] = newValue }
    }
}

/// A row that opens the project's detail: a plain button, the open one marked by a rule at its left and a light fill and by the selected trait.
struct OpensProject: ViewModifier {
    let project: UnitProject
    @Environment(\.projectOpening) private var opening

    @ViewBuilder
    func body(content: Content) -> some View {
        if let open = opening.open {
            let isSelected = opening.selected == project.key
            Button { open(project.key) } label: {
                content
                    .background(isSelected ? Theme.selectedFill : Color.clear)
                    .overlay(alignment: .leading) { if isSelected { Color.accentColor.frame(width: Theme.ruleWidth) } }
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isSelected ? .isSelected : [])
        } else {
            content
        }
    }
}

extension View {
    func opensProject(_ project: UnitProject) -> some View { modifier(OpensProject(project: project)) }
}

/// A project's detail, in the tab's place over the list it was opened from, or a screen pushed over it on a phone: a way back of its own in the tab's place, the text on the left (how far it is and its tasks by state) and the properties in a column on the right (under the text
/// when it is narrow). The way back is named for where it goes, and the heading takes the screen reader's focus when the detail opens.
struct ProjectDetailView: View {
    let project: UnitProject
    /// Every task of the unit: those of the project are listed.
    let tasks: [UnitTask]
    let teamName: String
    /// The team name a task row carries, `nil` where tasks come from one team only.
    let teamNameOf: ((String) -> String)?
    /// The team's name when its read failed and what shows is the project as it was last read.
    let unanswered: String?
    /// Where the priority is decided: `nil` where the app has no store of decisions, and the row only shows it.
    var priority: (org: String, store: TicketsStore)?
    /// Where the aim is read from: `nil` where the app does not read it, and the line is not drawn.
    var aim: AimSource?
    /// The way back of its own; `nil` on a screen pushed on the navigation stack, whose bar and swipe are the way back.
    let onBack: (() -> Void)?
    var backName: String = Ja.UnitTasks.Detail.back
    @AccessibilityFocusState private var isHeadingFocused: Bool

    var body: some View {
        let detail = UnitProjectDetail(project: project, tasks: tasks, teamName: teamName)
        VStack(alignment: .leading, spacing: Theme.spacing) {
            if let onBack {
                Button(action: onBack) {
                    Text(Ja.UnitTasks.Detail.backTo(backName)).font(.subheadline).frame(minHeight: 44, alignment: .leading)
                }
                .buttonStyle(.plain)
                .foregroundStyle(Color.accentColor)
                .accessibilityLabel(Ja.UnitTasks.Detail.backTo(backName))
            }
            if let unanswered {
                VStack(alignment: .leading, spacing: 2) {
                    Text(Ja.UnitTasks.teamsMissing).font(.subheadline).wrapping()
                    Text("・" + unanswered).font(.subheadline).wrapping()
                }
                .foregroundStyle(Theme.warning)
                .notice(Theme.warning)
            }
            DetailLayout {
                text(detail)
                properties(detail)
            }
        }
        .onAppear { isHeadingFocused = true }
    }

    /// The reference and the title, where the text is, how far the project is and its tasks by state.
    private func text(_ detail: UnitProjectDetail) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(detail.ref).font(.caption.monospaced()).foregroundStyle(.secondary).wrapping()
            AuthoredText(text: detail.title).font(.title2.weight(.semibold)).wrapping()
                .accessibilityAddTraits(.isHeader)
                .accessibilityFocused($isHeadingFocused)
            Text(Ja.UnitTasks.Detail.textOnBoard).font(.subheadline).foregroundStyle(.secondary).wrapping()
            GaugeBar(
                fraction: detail.total == 0 ? 0 : Double(detail.done) / Double(detail.total), end: Ja.UnitTasks.Detail.progressEnd(JaFormat.integer(detail.total)),
                spoken: Ja.UnitTasks.Detail.progress(JaFormat.integer(detail.done), JaFormat.integer(detail.total))
            )
            .padding(.vertical, 4)
            Text(detail.tally).font(.subheadline).foregroundStyle(.secondary).wrapping()
            if detail.tasks.isEmpty {
                Text(Ja.UnitTasks.Detail.noTasks).font(.subheadline).foregroundStyle(.secondary).wrapping()
            } else {
                VStack(alignment: .leading, spacing: 0) {
                    ForEach(UnitTaskList.groups(of: detail.tasks)) { TaskGroupView(group: $0, teamName: teamNameOf) }
                }
            }
        }
    }

    private func properties(_ detail: UnitProjectDetail) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            ForEach(Array(detail.properties.enumerated()), id: \.offset) { _, property in ProjectPropertyRow(property: property, project: project, priority: priority) }
            if let aim { ProjectAimRow(project: project, teamName: teamName, source: aim) }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.Detail.properties)
    }
}

/// One line of a project's properties: its name above, what it says below.
private struct ProjectPropertyRow: View {
    let property: UnitProjectDetail.Property
    let project: UnitProject
    let priority: (org: String, store: TicketsStore)?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(property.label).font(.caption).foregroundStyle(.secondary)
            value
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var value: some View {
        switch property {
        case .state(let state):
            HStack(spacing: 6) {
                StateIcon(state: state, isDecorative: true)
                Text(property.words).font(.subheadline).wrapping()
            }
        case .priority(let current):
            if let priority {
                PriorityControl(task: project.priorityTarget, current: current, org: priority.org, store: priority.store)
            } else {
                PriorityValue(priority: current, words: property.words)
            }
        case .lead:
            TaskTag(text: property.words)
        case .team:
            Text(property.words).font(.subheadline).wrapping()
        }
    }
}
#endif
