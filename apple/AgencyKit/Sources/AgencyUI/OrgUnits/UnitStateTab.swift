#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 状態 tab of a unit's page: what is happening in the unit now (`web/src/units/tabs/state/StateTab.tsx`). This part is the list of the unit's agents by what they are doing,
/// from the teams' views; the stream of what happened comes with its own slice. An agent no view names has no state to say, which is said and never drawn as idle.
struct UnitStateTab: View {
    let rows: [AgentRow]
    /// The teams are still being read: an agent with no reading yet is not one that has none.
    let isReading: Bool

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.UnitState.title).font(.headline)
                VStack(alignment: .leading, spacing: 4) {
                    Text(Ja.UnitState.Agents.title).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
                    if rows.isEmpty {
                        Text(Ja.UnitState.Agents.none).font(.subheadline).foregroundStyle(.secondary).wrapping()
                    } else {
                        ForEach(rows) { row in
                            AgentStateRow(row: row, line: UnitAgentList.line(of: row, isReading: isReading))
                        }
                    }
                }
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

/// One agent: the icon with its state mark, the name, and the line that says what they are doing and since when, and the line the team's runtime gives.
struct AgentStateRow: View {
    let row: AgentRow
    let line: AgentStateLine

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            icon
            VStack(alignment: .leading, spacing: 2) {
                Text(row.member.label).font(.subheadline.weight(.semibold)).wrapping()
                stateLine
                if let note = row.reading?.note, !note.isEmpty { AuthoredText(text: note).font(.caption).foregroundStyle(.secondary).wrapping() }
            }
        }
        .padding(.vertical, 6)
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var icon: some View {
        if case .state(let state, _) = line { MarkedIcon(name: .agent, state: state.mark) } else { Icon(.agent).accessibilityLabel(Ja.Icon.word(.agent)) }
    }

    @ViewBuilder
    private var stateLine: some View {
        switch line {
        case .state(let state, let since):
            HStack(spacing: 4) {
                Text(Ja.UnitState.state(state)).font(.subheadline).foregroundStyle(state == .working ? Color.green : Color.primary)
                if let since { Text(Ja.UnitState.Agents.since(JaFormat.clock(since))).font(.caption).foregroundStyle(.secondary) }
            }
        case .reading:
            // The state is the variable part: only it is a bar, the name above it is known.
            SkeletonLines(lines: 1)
        case .unreadable:
            Text(Ja.UnitState.Agents.unreadable).font(.subheadline).foregroundStyle(.secondary)
        }
    }
}
#endif
