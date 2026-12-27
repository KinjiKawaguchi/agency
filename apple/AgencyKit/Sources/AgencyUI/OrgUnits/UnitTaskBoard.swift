#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The tasks of a unit by state, side by side, the highest priority first (`web/src/pages/org-chart/ui/tabs/tasks/TaskBoard.tsx`): a column for each state from what is being worked on to what
/// waits, its head (the state and how many) stuck above it, at most `UnitTaskList.boardMost` items in a column and the rest counted. Flat: a line between the columns and between the
/// items, never a box. The columns keep their width and the board scrolls sideways when they do not fit; each column scrolls on its own and its head stays.
struct UnitTaskBoard: View {
    /// The narrowest a column is drawn; wider when the columns have room.
    static let columnWidth: CGFloat = 220

    let tasks: [UnitTask]
    /// Whether the column of the finished tasks is there too.
    let showDone: Bool
    /// The name of the unit a task's team runs, when tasks come from more than one team; a third line of an item is drawn only then.
    let teamName: ((String) -> String)?

    var body: some View {
        let columns = UnitTaskList.columns(of: tasks, showDone: showDone)
        GeometryReader { geometry in
            let width = max(Self.columnWidth, geometry.size.width / CGFloat(columns.count))
            ScrollView(.horizontal) {
                BoardColumns(columns: columns, teamName: teamName, width: width, isScrolling: true)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitTasks.Board.label)
    }
}

/// The columns of the board with the lines between them and above them. `isScrolling` is false only where a column's items are drawn all at once, as a capture does.
struct BoardColumns: View {
    let columns: [StateGroup]
    let teamName: ((String) -> String)?
    let width: CGFloat
    let isScrolling: Bool

    var body: some View {
        VStack(spacing: 0) {
            Theme.hairline.frame(height: 1)
            HStack(alignment: .top, spacing: 0) {
                ForEach(Array(columns.enumerated()), id: \.element.state) { index, column in
                    if index > 0 { Theme.hairline.frame(width: 1) }
                    BoardColumn(column: column, teamName: teamName, isScrolling: isScrolling).frame(width: width)
                }
            }
        }
    }
}

/// One state of the board: its head, then its items, the most that fit a column and how many are left.
struct BoardColumn: View {
    let column: StateGroup
    let teamName: ((String) -> String)?
    let isScrolling: Bool

    private var head: some View {
        let words = Ja.UnitTasks.Group.fold(Ja.UnitTasks.state(column.state), JaFormat.integer(column.tasks.count))
        return VStack(spacing: 0) {
            HStack(spacing: 8) {
                StateIcon(state: column.state, isDecorative: true)
                // The head grows with large text and wraps; the count is never cut.
                Text(words).font(.subheadline.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, Theme.rowInset)
            .frame(minHeight: 44)
            Theme.hairline.frame(height: 1)
        }
        .accessibilityElement(children: .ignore)
        .accessibilityAddTraits(.isHeader)
        .accessibilityLabel(Ja.UnitTasks.list(Ja.UnitTasks.state(column.state)))
        .accessibilityValue(words)
    }

    private var cards: some View {
        let shown = column.tasks.prefix(UnitTaskList.boardMost)
        let rest = column.tasks.count - shown.count
        return VStack(alignment: .leading, spacing: 0) {
            ForEach(Array(shown), id: \.key) { task in
                BoardCard(task: task, teamName: teamName?(task.nearestTeam))
                Theme.hairline.frame(height: 1)
            }
            if rest > 0 {
                Text(Ja.UnitTasks.Board.more(JaFormat.integer(rest))).font(.footnote).foregroundStyle(.secondary).wrapping()
                    .padding(.horizontal, Theme.rowInset).padding(.vertical, 8)
            }
        }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            head
            // The last item scrolls clear of the bottom, above a bar or the home indicator, and a short or empty column still has the whole height.
            if isScrolling { ScrollView { cards.padding(.bottom, Theme.gutter) } } else { cards }
        }
        .accessibilityElement(children: .contain)
    }
}

/// One task of a column: its priority, its reference and who holds it on the first line, its title on the second, and the team on a third only where tasks come from more than one. The
/// project and the pull requests are the list's, not the board's.
struct BoardCard: View {
    let task: UnitTask
    let teamName: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                PriorityIcon(priority: task.ticket.effectivePriority)
                Text(task.ticket.ref).font(.caption.monospaced()).foregroundStyle(.secondary).lineLimit(1)
                TaskTag(text: task.assigneeWords)
            }
            Text(task.ticket.title).font(.subheadline).fixedSize(horizontal: false, vertical: true)
            if let teamName { Text(teamName).font(.caption).foregroundStyle(.secondary).wrapping() }
        }
        .padding(.vertical, 8)
        .padding(.horizontal, Theme.rowInset)
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .opensTask(task)
    }
}
#endif
