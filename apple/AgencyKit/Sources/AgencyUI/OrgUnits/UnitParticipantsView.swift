#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The participants of a unit on its 状態 tab (`web/src/units/tabs/state/TeamLines.tsx`, `ParticipantLanes.tsx`, `BlockedWork.tsx`): what each team of the unit says of itself, the people and
/// agents by what they are doing, and the work that cannot move. A team still being read is its name and a bar where its counts will be; one that could not be read says so and is not counted.
struct UnitParticipantsView: View {
    let participants: UnitParticipants
    /// "Talk to" on an agent the node says may be written to; `nil` offers none.
    var talk: TalkEntry?
    let onOpenTeamDesk: (TeamScope) -> Void
    let onTryAgain: () -> Void

    @State private var isBlockedExpanded = false

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(Ja.UnitParticipants.title).font(.subheadline.weight(.semibold)).foregroundStyle(.secondary)
            ForEach(participants.teams, id: \.place.key) { line in
                TeamLineView(line: line, onOpenTeamDesk: onOpenTeamDesk, onTryAgain: onTryAgain)
            }
            if participants.lanes.isEmpty {
                if participants.isComplete { Text(Ja.UnitParticipants.none).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            } else {
                ForEach(participants.lanes, id: \.presence) { lane in
                    LaneView(lane: lane, isTeamShown: participants.teams.count > 1, talk: talk)
                }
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

/// One team of the unit: its name, then, once it has answered, how many of its participants are working and how many wait for the viewer (which opens the requests of that team).
struct TeamLineView: View {
    let line: TeamLine
    let onOpenTeamDesk: (TeamScope) -> Void
    let onTryAgain: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(line.place.label).font(.subheadline.weight(.semibold)).wrapping()
            switch line {
            case .loading:
                // The name is known; only the counts are to come.
                SkeletonLines(lines: 1)
            case .failed(_, let failure):
                FailedRegion(what: Ja.UnitParticipants.thisTeam, why: failure.reason, onTryAgain: onTryAgain)
            case .ready(let place, let source, let working, let total, let waitingOnYou):
                Text(Ja.UnitParticipants.summary(working: working, total: total)).font(.subheadline).wrapping()
                if waitingOnYou > 0 {
                    Button(Ja.UnitParticipants.waitingOnYou(waitingOnYou)) { onOpenTeamDesk(TeamScope(org: place.org, team: place.team)) }
                        .font(.subheadline).multilineTextAlignment(.leading)
                }
                if let notice = source.staleNotice(now: Date()) {
                    Text(notice).font(.footnote).foregroundStyle(.secondary).wrapping()
                }
            }
        }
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
                IconButton(name: .chat) { onTalk(talk) }.accessibilityLabel(Ja.Talk.talkToAgent(row.person.label))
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
