#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The projects of a unit's tasks: as bars of how far each moved where the node counts progress (`projectProgress`, for the owner), and as the list of projects as it is where it does
/// not, with no empty strip where the bars would be (`web/src/pages/org-chart/ui/tabs/tasks/progress/ProjectsProgress.tsx`).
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

/// Each project of the unit as one bar of its tasks: the dotted frame is all of them, the done ones fill it from the left, gray the ones done before the last 24 hours and then one part for
/// each window the node counted, the oldest first. Touching a part picks its window; touching the ring of a stalled project picks the projects that stalled. A pick fades what is not in it and
/// hides nothing.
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
        let reach = JaFormat.integer(answer.reachHours)
        VStack(alignment: .leading, spacing: 0) {
            top(names: names, reach: reach)
            if !cut.isEmpty { Text(Ja.ProjectProgress.cut).font(.footnote).foregroundStyle(.secondary).wrapping().padding(.horizontal, Theme.rowInset).padding(.bottom, 6) }
            ForEach(rows) { row in
                Theme.hairline.frame(height: 1)
                ProjectProgressRowView(row: row, names: names, reach: reach, picked: $picked)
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
            Text(Ja.ProjectProgress.pickedDone(names[index], JaFormat.integer(sum.tasks), JaFormat.integer(sum.projects))).font(.subheadline.weight(.semibold)).wrapping()
        }
    }

    /// The shades from the oldest window to the most recent, with the words of both ends.
    private func ramp(count: Int, reach: String) -> some View {
        HStack(spacing: 4) {
            Capsule().fill(ProjectProgressShade.before).frame(width: 14, height: 6)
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
    /// The gray of the tasks done before the last 24 hours.
    static let before = Color.secondary.opacity(0.3)

    static func color(_ index: Int, of count: Int) -> Color {
        let steps = max(1, count - 1)
        return Color.accentColor.opacity(1 - 0.6 * Double(index) / Double(steps))
    }
}

private struct ProjectProgressRowView: View {
    let row: ProjectProgressRow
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
                if row.isRead { Text(ProjectProgressRows.caption(of: row.bar)).font(.subheadline.weight(.semibold)).monospacedDigit() }
            }
            if row.isRead {
                ProjectProgressBar(row: row, names: names, picked: $picked)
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

/// One project's bar. The dotted frame is all of its tasks; the done ones fill it from the left: gray the ones done before the last 24 hours, then one part for each window the node counted,
/// the oldest first, in the colour of that window. Touching a part of a window picks it. A node that does not count by window gives one striped part of the done tasks, in no window's colour,
/// and nothing is said of the day.
private struct ProjectProgressBar: View {
    let row: ProjectProgressRow
    let names: [String]
    @Binding var picked: ProjectProgressPick?

    var body: some View {
        GeometryReader { proxy in
            HStack(spacing: 0) {
                ForEach(Array(ProjectProgressRows.parts(of: row.bar).enumerated()), id: \.offset) { _, part in
                    partView(part)
                        .frame(width: row.bar.whole == 0 ? 0 : proxy.size.width * Double(part.tasks) / Double(row.bar.whole))
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .clipShape(Capsule())
        }
        .frame(height: 26)
        .overlay(
            Capsule().strokeBorder(Color.secondary.opacity(0.7), style: StrokeStyle(lineWidth: 2, lineCap: .round, dash: [0.5, 5]))
        )
        .accessibilityElement(children: .contain)
        .accessibilityLabel(ProjectProgressRows.barLabel(of: row))
    }

    @ViewBuilder
    private func partView(_ part: ProjectBarPart) -> some View {
        switch part {
        case .before(let tasks):
            Rectangle().fill(ProjectProgressShade.before)
                .accessibilityElement(children: .ignore)
                .accessibilityLabel(Ja.ProjectProgress.doneBefore(JaFormat.integer(tasks)))
        case .unsplit:
            ProjectProgressStripes().stroke(Color.secondary.opacity(0.55), lineWidth: 2).clipped()
                .accessibilityHidden(true)
        case .window(let index, let tasks):
            Button { picked = picked == .window(index) ? nil : .window(index) } label: {
                Rectangle().fill(ProjectProgressShade.color(index, of: row.bar.byWindow?.count ?? 1)).opacity(isDimmed(index) ? 0.3 : 1)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(Ja.ProjectProgress.doneSegment(names[index], JaFormat.integer(tasks)))
        }
    }

    private func isDimmed(_ index: Int) -> Bool {
        if case .window(let picked)? = picked { return picked != index }
        return false
    }
}

/// Diagonal stripes: the part of the done tasks that no window is known for.
private struct ProjectProgressStripes: Shape {
    func path(in rect: CGRect) -> Path {
        var path = Path()
        var x = -rect.height
        while x < rect.width {
            path.move(to: CGPoint(x: x, y: rect.height))
            path.addLine(to: CGPoint(x: x + rect.height, y: 0))
            x += 8
        }
        return path
    }
}
#endif
