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

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Button(Ja.UnitPerson.back(backUnit?.label ?? Ja.OrgUnits.Page.back), action: onBack).font(.subheadline)
                if let page { head(of: page) } else { missing }
                if let now { nowSections(now) }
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
