#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The organization tab: the org chart and the participants and work, behind a switch at the top, as the web client groups them.
public struct OrganizationScreen: View {
    private let orgChart: OrgChartStore
    private let people: PeopleStore
    private let tickets: TicketsStore
    private let talk: TalkKit?
    private let onOpenDesk: () -> Void
    private let onOpenTeamDesk: (TeamScope) -> Void
    private let onOpenOrgResults: (String) -> Void
    private let onSignInAgain: () -> Void
    @Binding private var page: OrganizationPage
    /// The conversation a tapped reply names: the screen opens it and sets this back to `nil`.
    @Binding private var openConversation: ConversationRoute?
    /// The conversation opened from a card or from the list, on top of the page.
    @State private var conversations: [TalkTarget] = []

    /// - Parameters:
    ///   - tickets: the owner's screen of all the work; its page is offered only when the node lets the owner read it.
    ///   - talk: the talk with agents; `nil` draws no page of it and no "Talk to" on a card.
    ///   - page: the page shown; the shell sets it, for a banner that leads to the participants.
    ///   - openConversation: a conversation to open (from a tapped notification); the screen takes it once.
    ///   - onOpenDesk: shows the desk, for a team or a participant that waits on the viewer.
    ///   - onOpenTeamDesk: shows the desk on one team, a link on the heading of the team the chart is focused on.
    ///   - onOpenOrgResults: shows the evaluation of one org, a link on the same heading.
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        orgChart: OrgChartStore, people: PeopleStore, tickets: TicketsStore, talk: TalkKit? = nil, page: Binding<OrganizationPage>, openConversation: Binding<ConversationRoute?> = .constant(nil), onOpenDesk: @escaping () -> Void,
        onOpenTeamDesk: @escaping (TeamScope) -> Void, onOpenOrgResults: @escaping (String) -> Void, onSignInAgain: @escaping () -> Void
    ) {
        self.orgChart = orgChart
        self.people = people
        self.tickets = tickets
        self.talk = talk
        _page = page
        _openConversation = openConversation
        self.onOpenDesk = onOpenDesk
        self.onOpenTeamDesk = onOpenTeamDesk
        self.onOpenOrgResults = onOpenOrgResults
        self.onSignInAgain = onSignInAgain
    }

    /// The page drawn, and the one the switch shows selected: the chosen one when it is on offer, else the org chart.
    private var shownPage: OrganizationPage {
        OrganizationPage.shown(page, isTicketsAvailable: tickets.isAvailable, isTalkAvailable: talk?.store.isAvailable == true)
    }

    /// What a card needs to offer "Talk to": nothing without the talk, or until the node has let the owner read the agents.
    private var talkEntry: TalkEntry? {
        guard let talk, talk.store.isAvailable else { return nil }
        return talk.entry { conversations.append($0) }
    }

    /// The screens linked from the heading of the team the chart is focused on: the participants are another page of this screen (all of them, as on the web),
    /// the desk opens on the team and the results on its org.
    private var screenLinks: ChartScreenLinks {
        ChartScreenLinks(openPeople: { page = .people }, openDesk: onOpenTeamDesk, openResults: onOpenOrgResults)
    }

    public var body: some View {
        NavigationStack(path: $conversations) {
            VStack(spacing: 0) {
                Picker(Ja.Tabs.organization, selection: Binding(get: { shownPage }, set: { page = $0 })) {
                    ForEach(OrganizationPage.pages(isTicketsAvailable: tickets.isAvailable, isTalkAvailable: talk?.store.isAvailable == true), id: \.self) {
                        Text($0.title).tag($0)
                    }
                }
                .pickerStyle(.segmented)
                .padding(.horizontal, Theme.gutter)
                .padding(.vertical, 8)
                switch shownPage {
                case .orgChart:
                    OrgChartPage(store: orgChart, talk: talkEntry, screenLinks: screenLinks, onSignInAgain: onSignInAgain)
                case .tickets:
                    TicketsPage(store: tickets, onSignInAgain: onSignInAgain)
                case .people:
                    PeoplePage(store: people, talk: talkEntry, onOpenDesk: onOpenDesk, onSignInAgain: onSignInAgain)
                case .talk:
                    if let talk { TalkPage(store: talk.store, onOpen: { conversations.append($0) }, onSignInAgain: onSignInAgain) }
                }
            }
            .navigationTitle(Ja.Tabs.organization)
            // Whether the tickets page and the talk are offered is known only after the node has answered the owner.
            .task {
                await tickets.refresh()
                await talk?.store.refresh()
            }
            .onChange(of: openConversation, initial: true) { _, route in
                guard let route else { return }
                conversations = [TalkTarget(org: route.org, team: route.team, talkWith: route.talkWith)]
                openConversation = nil
            }
            .navigationDestination(for: TalkTarget.self) { target in
                if let talk, let agent = talk.store.agent(org: target.org, team: target.team, talkWith: target.talkWith) {
                    ConversationHost(agent: agent, kit: talk, onSignInAgain: onSignInAgain)
                } else if talk?.store.hasAnswered != true {
                    // Opened from a notification before the list of agents was read: the conversation is not gone, it is not read yet.
                    SkeletonCard().padding(Theme.gutter)
                } else {
                    Text(Ja.Talk.gone).font(.subheadline).foregroundStyle(.secondary).wrapping().padding(Theme.gutter)
                }
            }
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
        }
    }
}
#endif
