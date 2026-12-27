#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The participants of a unit on its 状態 tab (`web/src/pages/org-chart/ui/tabs/state/TeamNotices.tsx`, `ParticipantLanes.tsx`, `BlockedWork.tsx`): the teams it could not read as they are, the
/// people and agents by what they are doing, and the work that cannot move. A team still being read is a bar after the lanes; one that could not be read is named above them and
/// is not counted.
struct UnitParticipantsView: View {
    let participants: UnitParticipants
    /// "Talk to" on an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    let onTryAgain: () -> Void

    @State private var isBlockedExpanded = false

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.UnitParticipants.title).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
            if let notices = TeamNotices.of(participants.teams, now: Date()) { TeamNoticesView(notices: notices, onTryAgain: onTryAgain) }
            ForEach(participants.lanes, id: \.presence) { lane in
                LaneView(lane: lane, isTeamShown: participants.teams.count > 1, talk: talk)
            }
            // A team still being read has its place in the lanes as bars, and is never taken for nobody: "nobody" is what a read team that lists no one says.
            if participants.isReading {
                SkeletonLines(lines: 4)
            } else if participants.lanes.isEmpty, participants.isComplete {
                Text(Ja.UnitParticipants.none).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            if !participants.blocked.isEmpty { blockedWork }
        }
    }

    private var blockedWork: some View {
        let shown = isBlockedExpanded ? participants.blocked : Array(participants.blocked.prefix(UnitParticipants.blockedShown))
        return VStack(alignment: .leading, spacing: 4) {
            Text(Ja.UnitParticipants.Blocked.title).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
            ForEach(shown) { BlockedRowView(row: $0) }
            let hidden = UnitParticipants.hiddenBlocked(total: participants.blocked.count)
            if !isBlockedExpanded, hidden > 0 {
                Button(Ja.UnitParticipants.Blocked.more(hidden)) { isBlockedExpanded = true }.font(.subheadline)
            }
        }
    }
}

/// The teams the tab could not read as they are, in one block above the lanes: the ones that failed in one line, in the words of the lists that miss a team, with why; each copy
/// with its name, how old it is and why it was not renewed; and one button that reads them all again.
struct TeamNoticesView: View {
    let notices: TeamNotices
    let onTryAgain: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if !notices.failed.isEmpty {
                VStack(alignment: .leading, spacing: 2) {
                    (Text(Ja.Talk.teamsMissing) + Text(" ") + Text(notices.failed.joined(separator: ", ")).bold()).font(.subheadline).wrapping()
                    ForEach(notices.causes, id: \.self) { Text($0).font(.footnote).foregroundStyle(.secondary).wrapping() }
                }
                .accessibilityElement(children: .combine)
            }
            ForEach(notices.copies, id: \.place.key) { copy in
                VStack(alignment: .leading, spacing: 2) {
                    Text(copy.place.label).font(.subheadline.weight(.semibold)).wrapping()
                    Text(copy.notice).font(.footnote).foregroundStyle(.secondary).wrapping()
                }
                .accessibilityElement(children: .combine)
            }
            Button(Ja.Talk.readAgain, action: onTryAgain).buttonStyle(.bordered).font(.footnote)
        }
        .padding(.leading, 8)
        .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth) }
    }
}

/// One lane: the participants who are in a state, each with how long and what they are doing; the team's name on a row only when the unit has several teams.
struct LaneView: View {
    let lane: UnitParticipants.Lane
    let isTeamShown: Bool
    var talk: TalkEntry?

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.UnitParticipants.lane(lane.presence)).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
            ForEach(lane.rows) { row in
                ParticipantRowView(row: row, isTeamShown: isTeamShown, talk: talk?.target(org: row.place.org, team: row.place.team, talkWith: row.person.talkTarget), onTalk: talk?.open)
            }
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(Ja.UnitParticipants.lane(lane.presence))
    }
}

/// A participant: the icon with the state the team gives them, the name, since when (not for one who is not running or whose state is not known), and the line the runtime gives.
struct ParticipantRowView: View {
    let row: ParticipantRow
    let isTeamShown: Bool
    /// The conversation with them, when they are an agent the node lists one for.
    var talk: TalkTarget?
    var onTalk: ((TalkTarget) -> Void)?

    var body: some View {
        HStack(alignment: .top, spacing: 10) {
            icon
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 4) {
                    Text(row.person.label).font(.subheadline.weight(.semibold)).wrapping()
                    if let since { Text(Ja.UnitParticipants.since(JaFormat.clock(since))).font(.caption).foregroundStyle(.secondary) }
                }
                if isTeamShown { Text(row.place.label).font(.caption).foregroundStyle(.secondary).wrapping() }
                if !row.person.status.isEmpty { AuthoredText(text: row.person.status).font(.caption).foregroundStyle(.secondary).wrapping() }
            }
            Spacer(minLength: 0)
            if let talk, let onTalk {
                TalkToButton(agentLabel: row.person.label) { onTalk(talk) }
            }
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }

    private var since: Date? {
        switch row.person.state {
        case .away, .unknown: nil
        case .working, .idle: row.person.since?.date
        }
    }

    @ViewBuilder
    private var icon: some View {
        let name: IconName = row.person.kind == .agent ? .agent : .person
        if let mark = row.person.state.mark { MarkedIcon(name: name, state: mark) } else { Icon(name).accessibilityLabel(Ja.Icon.word(name)) }
    }
}

/// A work item that cannot move: its title, who holds it and in which team, why it is blocked and since when.
struct BlockedRowView: View {
    let row: BlockedRow

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            AuthoredText(text: row.item.title).font(.subheadline.weight(.semibold)).wrapping()
            Text(detail).font(.caption).foregroundStyle(.secondary).wrapping()
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }

    private var detail: String {
        let assignee = row.item.assignee ?? Ja.UnitParticipants.Blocked.unassigned
        let since = Ja.UnitParticipants.Blocked.since(JaFormat.shortDate(row.blocked.since))
        let why = Ja.UnitParticipants.Blocked.reason(row.blocked.reason).map { "\($0) \(since)" } ?? since
        return "\(row.item.ref) \(assignee) · \(row.place.label) · \(why)"
    }
}
#endif
