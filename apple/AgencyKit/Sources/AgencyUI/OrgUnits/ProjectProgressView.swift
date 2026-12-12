#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The projects of a unit's tasks: as bars of how far each moved where the node counts progress (`projectProgress`, for the owner), and as the list of projects as it is where it does
/// not, with no empty strip where the bars would be (`web/src/units/tabs/tasks/progress/ProjectsProgress.tsx`).
struct ProjectProgressSection: View {
    let projects: [UnitProject]
    let teamName: ((String) -> String)?
    let progress: ProjectsProgressStore?
    let org: String
    /// The teams of the unit: the progress of the org's other teams is not this tab's.
    let teams: [String]

    var body: some View {
        switch progress?.body(of: org) ?? .plain {
        case .plain:
            ProjectListView(projects: projects, teamName: teamName)
        case .loading:
            ProjectProgressSkeleton(projects: projects)
        case .failed:
            VStack(alignment: .leading, spacing: 6) {
                Text(Ja.ProjectProgress.failed).font(.subheadline).wrapping()
                Button { Task { await progress?.reload(org: org) } } label: {
                    Label(Ja.ProjectProgress.reload, systemImage: "arrow.clockwise").labelStyle(.iconOnly).frame(minWidth: 44, minHeight: 44)
                }
                .buttonStyle(.plain)
                .foregroundStyle(Color.accentColor)
                .accessibilityLabel(Ja.ProjectProgress.reload)
            }
            .notice(Theme.danger)
        case .answer(let answer):
            ProjectProgressBars(rows: ProjectProgressRows.rows(of: projects, answer: answer), answer: answer, cut: answer.cut.filter { teams.contains($0) })
        }
    }
}

/// The rows while the node is asked: the names, which the tickets already gave, and where the counts will be a placeholder.
struct ProjectProgressSkeleton: View {
    let projects: [UnitProject]

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(UnitTaskList.rows(of: projects)) { project in
                Theme.hairline.frame(height: 1)
                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 8) {
                        Text(UnitTaskItems.shortTitle(project.epic.ticket.title)).font(.subheadline.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
                        Text(project.epic.ticket.ref).font(.footnote).foregroundStyle(.secondary)
                    }
                    Capsule().fill(Theme.card).frame(height: 22).redacted(reason: .placeholder)
                }
                .padding(.vertical, 8)
                .padding(.horizontal, Theme.rowInset)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Ja.Loading.loading)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.ProjectProgress.label)
    }
}

/// Each project of the unit as one bar of its progress items over the windows the node counted, the oldest on the left and the most recent on the right, drawn against the longest bar
/// so that lengths compare. Touching a part of a bar picks its window; touching the ring of a stalled project picks the projects that stalled. A pick fades what is not in it and hides
/// nothing.
struct ProjectProgressBars: View {
    let rows: [ProjectProgressRow]
    let answer: ProjectsProgress
    /// The teams of the unit that did more than one read of the node holds: their oldest windows count less.
    let cut: [String]
    @State private var picked: ProjectProgressPick?

    /// `picked` is what is picked when the view is made: none, but for a rendering.
    init(rows: [ProjectProgressRow], answer: ProjectsProgress, cut: [String], picked: ProjectProgressPick? = nil) {
        self.rows = rows
        self.answer = answer
        self.cut = cut
        _picked = State(initialValue: picked)
    }

    var body: some View {
        let names = ProjectProgressRows.windowNames(answer.windowHours)
        let scale = ProjectProgressRows.scale(of: rows)
        let reach = JaFormat.integer(answer.reachHours)
        VStack(alignment: .leading, spacing: 0) {
            top(names: names, reach: reach)
            if !cut.isEmpty { Text(Ja.ProjectProgress.cut).font(.footnote).foregroundStyle(.secondary).wrapping().padding(.horizontal, Theme.rowInset).padding(.bottom, 6) }
            ForEach(rows) { row in
                Theme.hairline.frame(height: 1)
                ProjectProgressRowView(row: row, scale: scale, names: names, reach: reach, picked: $picked)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.ProjectProgress.label)
    }

    private func top(names: [String], reach: String) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            HStack(spacing: 8) {
                pickedLine(names: names)
                Spacer(minLength: 0)
                if picked != nil {
                    Button { picked = nil } label: { Image(systemName: "xmark").frame(minWidth: 44, minHeight: 44) }
                        .buttonStyle(.plain)
                        .accessibilityLabel(Ja.ProjectProgress.clear)
                }
            }
            ramp(count: names.count, reach: reach)
        }
        .padding(.horizontal, Theme.rowInset)
        .padding(.vertical, 6)
    }

    @ViewBuilder
    private func pickedLine(names: [String]) -> some View {
        switch picked {
        case nil:
            Text(Ja.ProjectProgress.projects(JaFormat.integer(rows.count))).font(.subheadline).foregroundStyle(.secondary)
        case .stalled?:
            Text(Ja.ProjectProgress.pickedStalled(JaFormat.integer(rows.filter(\.isStalled).count), JaFormat.integer(ProjectProgressRows.stalledHours))).font(.subheadline.weight(.semibold)).wrapping()
        case .window(let index)?:
            let sum = ProjectProgressRows.windowSum(of: rows, index: index)
            Text(Ja.ProjectProgress.picked(names[index], JaFormat.integer(sum.items), JaFormat.integer(sum.projects))).font(.subheadline.weight(.semibold)).wrapping()
        }
    }

    /// The shades from the oldest window to the most recent, with the words of both ends.
    private func ramp(count: Int, reach: String) -> some View {
        HStack(spacing: 4) {
            Text(Ja.ProjectProgress.rampFrom(reach))
            ForEach((0..<count).reversed(), id: \.self) { index in
                Capsule().fill(ProjectProgressShade.color(index, of: count)).frame(width: 14, height: 6)
            }
            Text(Ja.ProjectProgress.rampTo)
        }
        .font(.caption)
        .foregroundStyle(.secondary)
        .accessibilityHidden(true)
    }
}

/// The colour of a window: the most recent the strongest and the oldest the palest, each a step between.
enum ProjectProgressShade {
    static func color(_ index: Int, of count: Int) -> Color {
        let steps = max(1, count - 1)
        return Color.accentColor.opacity(1 - 0.6 * Double(index) / Double(steps))
    }
}

private struct ProjectProgressRowView: View {
    let row: ProjectProgressRow
    let scale: Int
    let names: [String]
    let reach: String
    @Binding var picked: ProjectProgressPick?
    @Environment(\.projectOpening) private var opening

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            HStack(spacing: 8) {
                ring
                Text(row.title).font(.subheadline.weight(.semibold)).fixedSize(horizontal: false, vertical: true)
                Text(row.ref).font(.footnote).foregroundStyle(.secondary).lineLimit(1)
                Spacer(minLength: 0)
                opener
                if row.counts != nil { Text(JaFormat.integer(row.total)).font(.subheadline.weight(.semibold)).monospacedDigit() }
            }
            if let counts = row.counts {
                ProjectProgressBar(row: row, counts: counts, scale: scale, names: names, picked: $picked)
                ProjectTasksBar(row: row)
                HStack {
                    Text(row.sinceSeconds.map { Ja.ProjectProgress.lastMove(ProjectProgressRows.duration(seconds: $0)) } ?? Ja.ProjectProgress.noMove(reach))
                        .font(.subheadline)
                        .foregroundStyle(row.isStalled ? Theme.warning : .secondary)
                        .fontWeight(row.isStalled ? .semibold : .regular)
                    Spacer(minLength: 0)
                    waiting
                }
            } else {
                Text(Ja.ProjectProgress.teamUnread).font(.footnote).foregroundStyle(.secondary).wrapping()
                HStack { Spacer(minLength: 0); waiting }
            }
        }
        .padding(.vertical, 8)
        .padding(.horizontal, Theme.rowInset)
        .opacity(ProjectProgressRows.isIn(row, picked: picked) ? 1 : 0.35)
    }

    /// A project that stalled has a dashed ring, which picks the projects that stalled; the rest have its room.
    @ViewBuilder
    private var ring: some View {
        if row.isStalled {
            Button { picked = picked == .stalled ? nil : .stalled } label: {
                Circle()
                    .strokeBorder(Theme.warning, style: StrokeStyle(lineWidth: 1.5, dash: [3, 2]))
                    .background(Circle().fill(picked == .stalled ? Theme.warning : .clear))
                    .frame(width: 12, height: 12)
                    .contentShape(Rectangle().inset(by: -16))
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Ja.ProjectProgress.stalled(JaFormat.integer(ProjectProgressRows.stalledHours)))
        } else {
            Color.clear.frame(width: 12, height: 12)
        }
    }

    /// The way into the project's detail, where the tab has one.
    @ViewBuilder
    private var opener: some View {
        if let open = opening.open {
            Button { open(row.key) } label: {
                Image(systemName: "arrow.up.right.square")
                    .frame(minWidth: 44, minHeight: 44)
                    .background(opening.selected == row.key ? Theme.selectedFill : Color.clear)
            }
            .buttonStyle(.plain)
            .foregroundStyle(Color.accentColor)
            .accessibilityLabel(Ja.ProjectProgress.open(row.title))
            .accessibilityAddTraits(opening.selected == row.key ? .isSelected : [])
        }
    }

    private var waiting: some View {
        HStack(spacing: 4) {
            Image(systemName: "clock")
            Text(JaFormat.integer(row.waiting)).monospacedDigit()
        }
        .font(.subheadline)
        .foregroundStyle(.secondary)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Ja.ProjectProgress.waiting(JaFormat.integer(row.waiting)))
    }
}

/// One project's bar: its windows from the oldest on the left to the most recent on the right, each as long as its share of the longest bar. A project with nothing in the windows is an
/// empty dashed track.
private struct ProjectProgressBar: View {
    let row: ProjectProgressRow
    let counts: [Int]
    let scale: Int
    let names: [String]
    @Binding var picked: ProjectProgressPick?

    var body: some View {
        if row.total == 0 {
            Capsule()
                .strokeBorder(Theme.hairline, style: StrokeStyle(lineWidth: 1, dash: [3, 3]))
                .frame(height: 22)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Ja.ProjectProgress.bar(row.title, JaFormat.integer(0)))
        } else {
            GeometryReader { proxy in
                HStack(spacing: 2) {
                    ForEach(Array(counts.enumerated()).reversed().filter { $0.element > 0 }, id: \.offset) { index, items in
                        Button { picked = picked == .window(index) ? nil : .window(index) } label: {
                            Rectangle().fill(ProjectProgressShade.color(index, of: counts.count)).opacity(isDimmed(index) ? 0.3 : 1)
                        }
                        .buttonStyle(.plain)
                        .frame(width: max(2, proxy.size.width * Double(items) / Double(scale)))
                        .accessibilityLabel(Ja.ProjectProgress.segment(names[index], JaFormat.integer(items)))
                    }
                }
                .clipShape(Capsule())
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(height: 22)
            .accessibilityElement(children: .contain)
            .accessibilityLabel(Ja.ProjectProgress.bar(row.title, JaFormat.integer(row.total)))
        }
    }

    private func isDimmed(_ index: Int) -> Bool {
        if case .window(let picked)? = picked { return picked != index }
        return false
    }
}

/// The project's tasks as one thin bar under its progress bar (`TasksBar` in `web/src/units/tabs/tasks/progress/ProgressBars.tsx`): the outline is all of them, gray the ones done before the
/// last 24 hours, the colour the ones done in them, and the words say how many. Nothing is drawn for a team that was not read, or a project with no tasks.
private struct ProjectTasksBar: View {
    let row: ProjectProgressRow

    var body: some View {
        if let inDay = row.doneIn24Hours, row.tasksTotal > 0 {
            let parts = ProjectProgressRows.taskParts(done: row.tasksDone, total: row.tasksTotal, inDay: inDay)
            let done = JaFormat.integer(row.tasksDone), whole = JaFormat.integer(parts.whole), day = JaFormat.integer(parts.day)
            HStack(spacing: 8) {
                GeometryReader { proxy in
                    HStack(spacing: 0) {
                        Rectangle().fill(Color.secondary.opacity(0.55)).frame(width: proxy.size.width * Double(parts.before) / Double(parts.whole))
                        Rectangle().fill(Color.accentColor).frame(width: proxy.size.width * Double(parts.day) / Double(parts.whole))
                        Spacer(minLength: 0)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .clipShape(Capsule())
                    .overlay(Capsule().strokeBorder(Theme.hairline, lineWidth: 1))
                }
                .frame(height: 8)
                .frame(minWidth: 40)
                Text(Ja.ProjectProgress.tasksDone(done, whole, day)).font(.footnote).foregroundStyle(.secondary).monospacedDigit().lineLimit(1).fixedSize()
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(Ja.ProjectProgress.tasksOf(row.title, done, whole, day))
        }
    }
}
#endif
