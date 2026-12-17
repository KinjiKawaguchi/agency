#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// What opens a task from a row of the list or a card of the board: the one that is open (kept after the way back, marked), the call that opens a task, and the task whose row takes the
/// screen reader's focus back. A row outside the tab has none, and is not pressed.
/// The call is made from a button's action, on the main actor, and never kept elsewhere: the value is passed through the environment of one view tree.
struct TaskOpening: Equatable, @unchecked Sendable {
    var selected: String?
    var focusRequest: String?
    var open: ((UnitTask) -> Void)?

    static let none = TaskOpening()

    static func == (left: TaskOpening, right: TaskOpening) -> Bool { left.selected == right.selected && left.focusRequest == right.focusRequest }
}

private struct TaskOpeningKey: EnvironmentKey { static let defaultValue = TaskOpening.none }

extension EnvironmentValues {
    var taskOpening: TaskOpening {
        get { self[TaskOpeningKey.self] }
        set { self[TaskOpeningKey.self] = newValue }
    }
}

/// A row or a card that opens the task's detail: a plain button, the open one marked by a rule at its left and a light fill and by the selected trait, and the one the way back returns to takes the
/// screen reader's focus.
struct OpensTask: ViewModifier {
    let task: UnitTask
    @Environment(\.taskOpening) private var opening
    @AccessibilityFocusState private var isFocused: Bool

    @ViewBuilder
    func body(content: Content) -> some View {
        if let open = opening.open {
            let isSelected = opening.selected == task.key
            Button { open(task) } label: {
                content
                    .background(isSelected ? Theme.selectedFill : Color.clear)
                    .overlay(alignment: .leading) { if isSelected { Color.accentColor.frame(width: Theme.ruleWidth) } }
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isSelected ? .isSelected : [])
            .accessibilityFocused($isFocused)
            .onChange(of: opening.focusRequest) { _, key in if key == task.key { isFocused = true } }
        } else {
            content
        }
    }
}

extension View {
    func opensTask(_ task: UnitTask) -> some View { modifier(OpensTask(task: task)) }
}

/// A task's detail, in the tab's place over the list or the board it was opened from, or a screen pushed over them on a phone: a way back of its own in the tab's place, the text on the left and the properties in a column on the right (under the text when it is narrow). The way back
/// is named for where it goes, and the heading takes the screen reader's focus when the detail opens.
struct UnitTaskDetailView: View {
    let task: UnitTask
    let teamName: String
    /// The team's name when its read failed and what shows is the task as it was last read.
    let unanswered: String?
    /// Where the priority is decided: `nil` where the app has no store of decisions, and the row only shows it.
    var priority: (org: String, store: TicketsStore)?
    /// The way back of its own; `nil` on a screen pushed on the navigation stack, whose bar and swipe are the way back.
    let onBack: (() -> Void)?
    /// What the way back is named for: the list it was opened from, or the page of the member whose task it was opened from.
    var backName: String = Ja.UnitTasks.Detail.back
    @AccessibilityFocusState private var isHeadingFocused: Bool

    var body: some View {
        let detail = UnitTaskDetail(task: task, teamName: teamName)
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

    /// The reference and the title in full, and where the text of the task is.
    private func text(_ detail: UnitTaskDetail) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(detail.ref).font(.caption.monospaced()).foregroundStyle(.secondary).wrapping()
            AuthoredText(text: detail.title).font(.title2.weight(.semibold)).wrapping()
                .accessibilityAddTraits(.isHeader)
                .accessibilityFocused($isHeadingFocused)
            Text(Ja.UnitTasks.Detail.textOnBoard).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }

    private func properties(_ detail: UnitTaskDetail) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            ForEach(Array(detail.properties.enumerated()), id: \.offset) { _, property in PropertyRow(property: property, task: task, priority: priority) }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.Detail.properties)
    }
}

/// One line of the properties: its name above, what it says below.
private struct PropertyRow: View {
    let property: UnitTaskDetail.Property
    let task: UnitTask
    let priority: (org: String, store: TicketsStore)?

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(property.label).font(.caption).foregroundStyle(.secondary)
            value
            if let note = property.note { Text(note).font(.caption).foregroundStyle(.secondary).wrapping() }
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
        case .priority(let current, _):
            if let priority {
                PriorityControl(task: task, current: current, org: priority.org, store: priority.store)
            } else {
                PriorityValue(priority: current, words: property.words)
            }
        case .assignee:
            TaskTag(text: property.words)
        default:
            Text(property.words).font(.subheadline).wrapping()
        }
    }
}

/// The priority as it is: its mark and word.
struct PriorityValue: View {
    let priority: TicketPriority?
    let words: String

    var body: some View {
        HStack(spacing: 6) {
            PriorityIcon(priority: priority).accessibilityHidden(true)
            Text(words).font(.subheadline).wrapping()
        }
    }
}

/// The text and the properties of a detail: the properties in a column of their own width to the right of the text when there is room (`Theme.detailBesideFrom`), under it when there is not.
struct DetailLayout: Layout {
    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        guard subviews.count == 2 else { return .zero }
        let width = proposal.width ?? Theme.detailBesideFrom
        let (text, properties) = sizes(in: width, subviews)
        return Self.isBeside(width) ? CGSize(width: width, height: max(text.height, properties.height)) : CGSize(width: width, height: text.height + Theme.spacing * 2 + properties.height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        guard subviews.count == 2 else { return }
        let (text, properties) = sizes(in: bounds.width, subviews)
        if Self.isBeside(bounds.width) {
            subviews[0].place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: text.width, height: nil))
            subviews[1].place(at: CGPoint(x: bounds.maxX - properties.width, y: bounds.minY), anchor: .topLeading, proposal: ProposedViewSize(width: properties.width, height: nil))
        } else {
            subviews[0].place(at: bounds.origin, anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil))
            subviews[1].place(at: CGPoint(x: bounds.minX, y: bounds.minY + text.height + Theme.spacing * 2), anchor: .topLeading, proposal: ProposedViewSize(width: bounds.width, height: nil))
        }
    }

    private static func isBeside(_ width: CGFloat) -> Bool { width >= Theme.detailBesideFrom }

    private func sizes(in width: CGFloat, _ subviews: Subviews) -> (text: CGSize, properties: CGSize) {
        if Self.isBeside(width) {
            let column = Theme.detailPropertiesWidth
            let text = subviews[0].sizeThatFits(ProposedViewSize(width: width - column - Theme.gutter, height: nil))
            return (CGSize(width: width - column - Theme.gutter, height: text.height), subviews[1].sizeThatFits(ProposedViewSize(width: column, height: nil)))
        }
        return (subviews[0].sizeThatFits(ProposedViewSize(width: width, height: nil)), subviews[1].sizeThatFits(ProposedViewSize(width: width, height: nil)))
    }
}
#endif
