#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// The readings of the aims of the unit's teams under the goals (`ReadingsSection.tsx`): by team, for each aim how its KPI stood before the work shipped and after it, or why it cannot be said.
/// Like the numbers beside the goals they are the owner's, so for anyone else nothing is drawn and nothing is said, and a plain cover goes over them whenever the iPhone app is not in front.
struct UnitReadingsSection: View {
    let content: UnitReadings.Body

    var body: some View {
        switch content {
        case .hidden:
            EmptyView()
        case .unread:
            Text(Ja.UnitGoal.readingsUnread).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .loading:
            section { SkeletonCard(lines: 3) }
        case .none:
            section { Text(Ja.UnitGoal.readingsNone).font(.subheadline).foregroundStyle(.secondary).wrapping() }
        case .teams(let teams):
            section { ForEach(teams) { GoalReadingTeam(team: $0) } }
        }
    }

    private func section<Content: View>(@ViewBuilder _ rows: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.Outcomes.Readings.title).font(.headline).accessibilityAddTraits(.isHeader)
                Text(Ja.Outcomes.Readings.lead).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            rows()
        }
        .coveredWhenInactive()
    }
}

private struct GoalReadingTeam: View {
    let team: UnitReadings.Team

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(team.heading).font(.subheadline.weight(.semibold)).accessibilityAddTraits(.isHeader)
            ForEach(team.rows) { GoalReadingCard(row: $0, overlap: team.overlap(of: $0)) }
        }
    }
}

/// One aim of a team's plan: why it can or cannot be read, and, when it can, the two numbers and how they moved. Never "because".
private struct GoalReadingCard: View {
    let row: ReadingLine
    let overlap: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(row.epic).font(.subheadline.weight(.semibold)).wrapping()
            Text(row.aim).font(.caption).foregroundStyle(.secondary).wrapping()
            Text(row.headline).font(.subheadline).wrapping()
            if let movement = row.movement, let text = row.movementText { GoalReadingMove(movement: movement, text: text) }
            if let note = row.note { Text(note).font(.caption).foregroundStyle(.secondary).wrapping() }
            if let overlap { Text(overlap).font(.caption).foregroundStyle(.secondary).wrapping() }
        }
        .card()
        .accessibilityElement(children: .combine)
    }
}

/// How the measure moved, a symbol and its words, coloured by whether it is the better way. The words say the same as the colour, so nothing depends on seeing it.
private struct GoalReadingMove: View {
    let movement: Movement
    let text: String

    private var symbol: String {
        switch movement.direction {
        case .rose: "arrow.up.right"
        case .fell: "arrow.down.right"
        case .unchanged: "equal"
        }
    }

    private var color: Color {
        switch movement.tone {
        case .better: .green
        case .worse: Theme.danger
        case .neutral: .secondary
        }
    }

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: 6) {
            Image(systemName: symbol).accessibilityHidden(true)
            Text(text).wrapping()
        }
        .font(.subheadline.weight(.semibold))
        .foregroundStyle(color)
    }
}
#endif
