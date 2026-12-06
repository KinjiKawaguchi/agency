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
    /// The conversation with an org agent (`ChartMember.id`) when the node lists one, which the talk icon at the end of the row opens.
    let talkAgent: (String) -> TalkableAgent?
    let onTalk: (TalkableAgent) -> Void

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
                            AgentStateRow(row: row, line: UnitAgentList.line(of: row, isReading: isReading), talk: talkAgent(row.member.id), onTalk: onTalk)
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

/// One agent: the icon with its state mark (its name for a screen reader says the state), the name, how long ago in the fewest words for what is working or idle (the time it
/// began is its help and its label), the line the team's runtime gives, and at the end the talk icon when the node lists a conversation with them.
struct AgentStateRow: View {
    let row: AgentRow
    let line: AgentStateLine
    let talk: TalkableAgent?
    let onTalk: (TalkableAgent) -> Void

    var body: some View {
        HStack(alignment: .center, spacing: 10) {
            icon
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 6) {
                    Text(row.member.label).font(.subheadline.weight(.semibold)).wrapping()
                    if let since = UnitAgentList.shownSince(line) { time(since) }
                }
                if case .reading = line { SkeletonLines(lines: 1) }
                if case .unreadable = line { Text(Ja.UnitState.Agents.unreadable).font(.subheadline).foregroundStyle(.secondary) }
                if let note = row.reading?.note, !note.isEmpty { AuthoredText(text: note).font(.caption).foregroundStyle(.secondary).wrapping() }
            }
            Spacer(minLength: 0)
            if let talk {
                IconButton(name: .chat) { onTalk(talk) }
                    .accessibilityLabel(Ja.Talk.talkToAgent(row.member.label))
            }
        }
        .padding(.vertical, 6)
        .accessibilityElement(children: .contain)
    }

    private func time(_ since: Date) -> some View {
        Text(Ago.short(from: since, now: Date())).font(.caption).foregroundStyle(.secondary)
            .help(Ja.UnitState.Agents.since(JaFormat.dateTime(since)))
            .accessibilityLabel(Ja.UnitState.Agents.since(JaFormat.dateTime(since)))
    }

    @ViewBuilder
    private var icon: some View {
        if case .state(let state, _) = line { MarkedIcon(name: .agent, state: state.mark) } else { Icon(.agent).accessibilityLabel(Ja.Icon.word(.agent)) }
    }
}
#endif
