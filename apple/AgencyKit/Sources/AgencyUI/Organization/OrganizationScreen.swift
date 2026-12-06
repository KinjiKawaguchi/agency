#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The organization entry: the org chart, the tree of units, the tasks, the participants and work, and, until each unit's own page carries them, the team overview and the results, behind a switch at the top.
public struct OrganizationScreen: View {
    private let orgChart: OrgChartStore
    private let people: PeopleStore
    private let tickets: TicketsStore
    private let outcomes: OutcomesStore?
    private let talk: TalkKit?
    private let onOpenDesk: () -> Void
    private let onOpenTeamDesk: (TeamScope) -> Void
    private let onOpenOrgResults: (String) -> Void
    private let onOpenConversation: (ConversationRoute) -> Void
    private let onSignInAgain: () -> Void
    private let extraPage: (OrganizationPage) -> AnyView
    @Binding private var page: OrganizationPage
    @Binding private var unitToOpen: UnitRoute?

    /// - Parameters:
    ///   - tickets: the owner's screen of all the work; its page is offered only when the node lets the owner read it.
    ///   - talk: the talk with agents; `nil` draws no "Talk to" on a card.
    ///   - page: the page shown; the shell sets it, for a banner that leads to the participants.
    ///   - unitToOpen: the unit a link names (the link 組織で見る of a conversation), which the page of units takes; the viewer's own choice of a page forgets it.
    ///   - onOpenConversation: shows a conversation, in the talk entry (a "Talk to" on a card).
    ///   - extraPage: the pages the shell draws (the team overview and the results), which hold their own stores.
    ///   - onOpenDesk: shows the desk, for a team or a participant that waits on the viewer.
    ///   - onOpenTeamDesk: shows the desk on one team, a link on the heading of the team the chart is focused on.
    ///   - onOpenOrgResults: shows the evaluation of one org, a link on the same heading.
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        orgChart: OrgChartStore, people: PeopleStore, tickets: TicketsStore, outcomes: OutcomesStore? = nil, talk: TalkKit? = nil, page: Binding<OrganizationPage>, unitToOpen: Binding<UnitRoute?> = .constant(nil), onOpenDesk: @escaping () -> Void,
        onOpenTeamDesk: @escaping (TeamScope) -> Void, onOpenOrgResults: @escaping (String) -> Void, onOpenConversation: @escaping (ConversationRoute) -> Void = { _ in },
        onSignInAgain: @escaping () -> Void, extraPage: @escaping (OrganizationPage) -> AnyView = { _ in AnyView(EmptyView()) }
    ) {
        self.orgChart = orgChart
        self.people = people
        self.tickets = tickets
        self.outcomes = outcomes
        self.talk = talk
        _page = page
        _unitToOpen = unitToOpen
        self.onOpenDesk = onOpenDesk
        self.onOpenTeamDesk = onOpenTeamDesk
        self.onOpenOrgResults = onOpenOrgResults
        self.onOpenConversation = onOpenConversation
        self.onSignInAgain = onSignInAgain
        self.extraPage = extraPage
    }

    /// The page drawn, and the one the switch shows selected: the chosen one when it is on offer, else the org chart.
    private var shownPage: OrganizationPage {
        OrganizationPage.shown(page, isTicketsAvailable: tickets.isAvailable, hasUnits: orgChart.hasUnits)
    }

    /// What a card needs to offer "Talk to": nothing without the talk, or until the node has let the owner read the agents.
    private var talkEntry: TalkEntry? {
        guard let talk, talk.store.isAvailable else { return nil }
        return talk.entry { onOpenConversation(ConversationRoute(org: $0.org, team: $0.team, talkWith: $0.talkWith)) }
    }

    /// The screens linked from the heading of the team the chart is focused on: the participants are another page of this screen (all of them, as on the web),
    /// the desk opens on the team and the results on its org.
    private var screenLinks: ChartScreenLinks {
        ChartScreenLinks(openPeople: { page = .people }, openDesk: onOpenTeamDesk, openResults: onOpenOrgResults)
    }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                UnderlineTabs(
                    items: OrganizationPage.pages(isTicketsAvailable: tickets.isAvailable, hasUnits: orgChart.hasUnits), title: \.title,
                    label: Ja.Tabs.organization, selection: Binding(get: { shownPage }, set: { unitToOpen = nil; page = $0 })
                )
                .padding(.horizontal, Theme.gutter)
                switch shownPage {
                case .orgChart:
                    OrgChartPage(store: orgChart, talk: talkEntry, screenLinks: screenLinks, onSignInAgain: onSignInAgain)
                case .units:
                    UnitsPage(store: orgChart, tickets: tickets, outcomes: outcomes, talk: talkEntry, toOpen: $unitToOpen, onOpenTeamDesk: onOpenTeamDesk, onSignInAgain: onSignInAgain)
                case .tickets:
                    TicketsPage(store: tickets, onSignInAgain: onSignInAgain)
                case .people:
                    PeoplePage(store: people, talk: talkEntry, onOpenDesk: onOpenDesk, onSignInAgain: onSignInAgain)
                case .overview, .results:
                    extraPage(shownPage)
                }
            }
            .navigationTitle(Ja.Tabs.organization)
            // Whether the tasks page and the "Talk to" of a card are offered is known only after the node has answered the owner.
            .task {
                await tickets.refresh()
                await outcomes?.refresh()
                await talk?.store.refresh()
            }
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
        }
    }
}
#endif
