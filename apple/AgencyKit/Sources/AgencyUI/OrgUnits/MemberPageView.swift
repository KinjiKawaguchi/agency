#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The page of a person or an agent, opened from a row of the unit tree (`web/src/units/person/PersonPage.tsx`): the way back to the unit it was opened from, their face and name, their
/// kind with what the head says of them (the viewer's turn, waiting on someone else, or the state their team gives and since when), the line their team's runtime gives, and the
/// request that holds them up when they wait for the viewer. A member the chart does not have says so. What a team has not said is a bar while the teams are read, never a value of
/// the app's.
struct MemberPageView: View {
    /// What the page says of the member; `nil` for one the chart does not have.
    let page: MemberPage?
    /// The unit the page was opened from, which the way back goes to; `nil` for a member opened from the org itself.
    let backUnit: ChartUnit?
    /// The conversation with the agent when the node lists one, which the talk icon beside the name opens.
    let talk: TalkableAgent?
    let onBack: () -> Void
    let onTalk: (TalkableAgent) -> Void
    /// What they are doing now, and for the viewer's own page what waits for their answer; `nil` for a member the chart does not have.
    var now: MemberNow?
    /// Opens a request of the viewer in the inbox, by its desk key.
    let onOpenRequest: (String) -> Void
    /// Opens the inbox on every team.
    var onOpenInbox: () -> Void = {}
    /// The tasks they hold, and the way to each: a task opens in its team's tasks tab, the backlog as the tab narrowed to the name their team gives them.
    var held: HeldSection = .hidden
    /// What a team is called, by its id: the unit's label where the chart has one.
    var teamLabel: (String) -> String = { $0 }
    var onOpenTask: (UnitTask) -> Void = { _ in }
    var onOpenBacklog: (HeldTasks.Backlog) -> Void = { _ in }
    /// Asks for the tickets again after a read that failed.
    var onRetryHeld: () -> Void = {}
    /// What they may do; `nil` for a member the chart does not have.
    var permissions: [MemberPermission]?
    /// The units they are in, each opening that unit's page; `nil` for a member the chart does not have.
    var places: [MemberPlace]?
    var onOpenUnit: (String) -> Void = { _ in }
    /// What moved under their name in the last hours; `.hidden` says nothing.
    var recent: MemberRecent.Section = .hidden

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Button(Ja.UnitPerson.back(backUnit?.label ?? Ja.OrgUnits.Page.back), action: onBack).font(.subheadline)
                if let page { head(of: page) } else { missing }
                if let now { nowSections(now) }
                recentSection
                heldSection
                permissionsSection
                placesSection
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    private var missing: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.UnitPerson.notFoundTitle).font(.headline)
            Text(Ja.UnitPerson.notFoundText).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
    }

    private func head(of page: MemberPage) -> some View {
        let member = page.member
        let isAgent = member.kind == .agent
        return HStack(alignment: .top, spacing: 12) {
            Face(label: member.label, kind: isAgent ? .agent : .human, size: .large)
            VStack(alignment: .leading, spacing: 4) {
                HStack(spacing: 8) {
                    Text(member.label).font(.title3.weight(.semibold)).wrapping()
                    if let talk { IconButton(name: .chat) { onTalk(talk) }.accessibilityLabel(Ja.Talk.talkToAgent(member.label)) }
                }
                Text(Ja.UnitPerson.headLine(kind: isAgent ? Ja.UnitPerson.kindAgent : Ja.UnitPerson.kindPerson, head: page.head))
                    .font(.subheadline).foregroundStyle(.secondary).wrapping()
                if page.isStateAwaited { SkeletonLines(lines: 1) }
                if !page.note.isEmpty { AuthoredText(text: page.note).font(.subheadline).foregroundStyle(.secondary).wrapping() }
                awaited(page.awaited)
            }
        }
    }

    /// The tasks they hold: in progress, waiting for release and next, by project, and how many are in the backlog. The words stay while the number is read, and only the number is a bar.
    @ViewBuilder
    private var heldSection: some View {
        switch held {
        case .hidden:
            EmptyView()
        case .awaited:
            section(Ja.UnitPerson.Held.title) { SkeletonLines(lines: 1) }
        case .unnamed(let isAgent, let unread):
            section(Ja.UnitPerson.Held.title) {
                Text(unread.isEmpty ? (isAgent ? Ja.UnitPerson.Held.unnamed : Ja.UnitPerson.Held.unnamedMember) : Ja.UnitPerson.Held.unread(unread))
                    .font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
        case .failed(let why):
            FailedRegion(what: Ja.UnitPerson.Held.title, why: why, onTryAgain: onRetryHeld)
        case .known(let tasks, let unread):
            section("\(Ja.UnitPerson.Held.title) \(JaFormat.integer(tasks.count))") {
                if tasks.groups.isEmpty && unread.isEmpty { Text(Ja.UnitPerson.Held.empty).font(.subheadline).foregroundStyle(.secondary).wrapping() }
                ForEach(Array(tasks.groups.enumerated()), id: \.offset) { _, group in heldGroup(group) }
                ForEach(tasks.backlog, id: \.team) { backlog in
                    Button(Ja.UnitPerson.Held.backlog(backlog.count, teamLabel(backlog.team))) { onOpenBacklog(backlog) }.font(.subheadline)
                }
                if !unread.isEmpty { Text(Ja.UnitPerson.Held.unread(unread)).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            }
        }
    }

    /// What moved under their name: the newest events of the teams that report them. The words stay while the events are read, and only the list is a bar.
    @ViewBuilder
    private var recentSection: some View {
        switch recent {
        case .hidden:
            EmptyView()
        case .noTeam:
            section(Ja.UnitPerson.Recent.title) { Text(Ja.UnitPerson.Recent.noTeam).font(.subheadline).foregroundStyle(.secondary).wrapping() }
        case .awaited:
            section(Ja.UnitPerson.Recent.title) { SkeletonLines(lines: 2) }
        case .known(let rows, let unread, let isEmpty):
            section(Ja.UnitPerson.Recent.title) {
                if isEmpty { Text(Ja.UnitPerson.Recent.empty).font(.subheadline).foregroundStyle(.secondary).wrapping() }
                ForEach(rows) { recentRow($0) }
                if !unread.isEmpty { Text(Ja.UnitPerson.Recent.unread(unread)).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            }
        }
    }

    private func recentRow(_ row: MemberRecent.Row) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Text(JaFormat.clock(row.at)).font(.caption.monospacedDigit()).foregroundStyle(.secondary)
            VStack(alignment: .leading, spacing: 2) {
                if let team = row.team { Text(team).font(.caption).foregroundStyle(.secondary).wrapping() }
                (Text(row.line.words).fontWeight(row.line.isSummary ? .regular : .semibold) + Text(" ") + Text(row.line.text).foregroundStyle(row.line.isSummary ? Color.primary : .secondary))
                    .font(.subheadline).wrapping()
            }
        }
    }

    /// What they may do, as short lines: what they decide, sign and read.
    @ViewBuilder
    private var permissionsSection: some View {
        if let permissions, !permissions.isEmpty {
            section(Ja.UnitPerson.Permissions.title) {
                ForEach(permissions) { permission in Text(permission.words).font(.subheadline).wrapping() }
            }
        }
    }

    /// The units they are in: their main unit, the ones they also serve and the ones they head, each a way into that unit's page.
    @ViewBuilder
    private var placesSection: some View {
        if let places, !places.isEmpty {
            section(Ja.UnitPerson.Where.title) {
                VStack(alignment: .leading, spacing: 0) { ForEach(places) { place in placeRow(place) } }
            }
        }
    }

    private func placeRow(_ place: MemberPlace) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Button { onOpenUnit(place.unit) } label: {
                Text(place.label).font(.subheadline).multilineTextAlignment(.leading).frame(minHeight: 36, alignment: .leading).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .foregroundStyle(Color.accentColor)
            .accessibilityAddTraits(.isLink)
            if !place.tagLine.isEmpty { Text(place.tagLine).font(.subheadline).foregroundStyle(.secondary).wrapping() }
        }
    }

    private func heldGroup(_ group: HeldTasks.Group) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(group.project?.title ?? Ja.UnitPerson.Held.noProject).font(.subheadline.weight(.semibold)).wrapping()
            ForEach(group.tasks) { task in
                Button { onOpenTask(task) } label: {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text(UnitTaskItems.shortTitle(task.ticket.title)).font(.subheadline).multilineTextAlignment(.leading)
                        Spacer(minLength: 8)
                        Text(Ja.UnitTasks.state(task.ticket.status)).font(.caption).foregroundStyle(.secondary)
                    }
                    .frame(minHeight: 36)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .accessibilityAddTraits(.isLink)
            }
        }
    }

    /// The viewer's own page has, first, what waits for their answer; then what the member is doing now, which for now is only why there is no state to say.
    @ViewBuilder
    private func nowSections(_ now: MemberNow) -> some View {
        if let waiting = now.waiting {
            section(Ja.UnitPerson.Now.Waiting.title) { waitingOnYou(waiting) }
        }
        if let unknown = now.unknown {
            section(now.isViewer ? Ja.UnitPerson.Now.titleYou : Ja.UnitPerson.Now.title) {
                Text(Ja.UnitPerson.Now.unknown(unknown)).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    private func section<Content: View>(_ title: String, @ViewBuilder content: () -> Content) -> some View {
        VStack(alignment: .leading, spacing: 6) {
            Text(title).font(.headline).accessibilityAddTraits(.isHeader)
            content()
        }
        .padding(.top, 4)
    }

    @ViewBuilder
    private func waitingOnYou(_ waiting: WaitingOnYou) -> some View {
        if waiting == .loading {
            SkeletonLines(lines: 1)
        } else {
            ForEach(Array(Ja.UnitPerson.Now.Waiting.sentences(waiting).enumerated()), id: \.offset) { _, sentence in
                Text(sentence).font(.subheadline).foregroundStyle(waiting.total == 0 ? .secondary : .primary).wrapping()
            }
            if waiting.total > 0 {
                Button(Ja.UnitPerson.Now.Waiting.inbox, action: onOpenInbox).font(.subheadline)
            }
        }
    }

    /// When they wait for the viewer's answer: the title of the request that holds them up, which opens it in the inbox, and how many more there are.
    @ViewBuilder
    private func awaited(_ requests: [AwaitedRequest]) -> some View {
        if let first = requests.first {
            VStack(alignment: .leading, spacing: 2) {
                Button { onOpenRequest(first.deskKey) } label: {
                    Text(Ja.UnitPerson.Participants.waitingForAnswer(first.title)).font(.subheadline).multilineTextAlignment(.leading)
                }
                .buttonStyle(.plain).foregroundStyle(Color.accentColor)
                if requests.count > 1 { Text(Ja.UnitPerson.Participants.moreRequests(requests.count - 1)).font(.subheadline).foregroundStyle(.secondary) }
            }
        }
    }
}
#endif
