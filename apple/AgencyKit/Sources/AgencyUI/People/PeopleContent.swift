#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// One team: its participants, its work, its epics.
struct TeamSectionView: View {
    let section: PeopleSection
    let now: Date
    var talk: TalkEntry?
    var onOpenDesk: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.spacing) {
            Text(section.title).font(.title3.weight(.semibold)).wrapping()
            Text(section.summary).font(.subheadline).foregroundStyle(.secondary).wrapping()
            if let notice = ReplicaNotice.text(for: section.team, now: now) {
                Text(notice).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            ForEach(section.cards) { card in
                ParticipantCardView(
                    card: card, onOpenDesk: onOpenDesk,
                    talkTarget: talk?.target(org: section.team.view.org, team: section.team.view.team, talkWith: card.person.talkTarget),
                    onTalk: talk?.open
                )
            }
            WorkSection(doing: section.doing, blocked: section.blocked)
            EpicSection(epics: section.epics)
        }
    }
}

/// Every team's participants, work and epics. The content only: the screen around it adds the title,
/// pull to reload and the banners.
struct PeopleContent: View {
    let sections: [PeopleSection]
    let failures: [String: String]
    let now: Date
    var talk: TalkEntry?
    var onOpenDesk: (() -> Void)?
    var onTryAgain: (() -> Void)?

    var body: some View {
        VStack(alignment: .leading, spacing: 28) {
            if sections.isEmpty && failures.isEmpty {
                Text(Ja.People.noTeams).font(.subheadline).foregroundStyle(.secondary).wrapping()
            }
            ForEach(failures.sorted { $0.key < $1.key }, id: \.key) { team, reason in
                FailedRegion(what: Ja.People.team(team), why: reason, onTryAgain: onTryAgain)
            }
            ForEach(sections) { TeamSectionView(section: $0, now: now, talk: talk, onOpenDesk: onOpenDesk) }
        }
    }
}
#endif
