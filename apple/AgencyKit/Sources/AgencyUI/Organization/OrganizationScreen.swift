#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The organization entry: the tree of units with the unit's page beside it, and, until the budget of a unit's page carries them, the costs, behind a switch at the top.
public struct OrganizationScreen: View {
    private let orgChart: OrgChartStore
    private let tickets: TicketsStore
    private let outcomes: OutcomesStore?
    private let budgets: UnitBudgetsStore?
    private let costs: CostsStore
    private let talk: TalkKit?
    private let onOpenConversation: (ConversationRoute) -> Void
    private let onOpenRequest: (String) -> Void
    private let onOpenInbox: () -> Void
    private let onSignInAgain: () -> Void
    @Binding private var page: OrganizationPage
    @Binding private var unitToOpen: UnitRoute?

    /// - Parameters:
    ///   - tickets: the owner's screen of all the work, which the タスク tab of a unit's page draws.
    ///   - outcomes: the owner's numbers, which the 成果 tab draws; `nil` offers no tab.
    ///   - budgets: the weekly budget of each unit, which the 予算 tab draws; `nil` offers no tab.
    ///   - costs: what funds the work and how fast it is used, a page of this screen until the budget of a unit's page carries it.
    ///   - talk: the talk with agents; `nil` draws no "Talk to" on a member.
    ///   - page: the page shown.
    ///   - unitToOpen: the unit a link names (the link 組織で見る of a conversation, a banner), which the page of units takes; the viewer's own choice of a page forgets it.
    ///   - onOpenConversation: shows a conversation, in the talk entry (a "Talk to" on a member).
    ///   - onOpenInbox: shows the inbox on every team (the link on the owner's own page).
    ///   - onOpenRequest: shows a request of the viewer in the inbox (the link on the page of a member who waits for their answer), by its desk key.
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        orgChart: OrgChartStore, tickets: TicketsStore, outcomes: OutcomesStore? = nil, budgets: UnitBudgetsStore? = nil, costs: CostsStore, talk: TalkKit? = nil, page: Binding<OrganizationPage>,
        unitToOpen: Binding<UnitRoute?> = .constant(nil), onOpenConversation: @escaping (ConversationRoute) -> Void = { _ in },
        onOpenRequest: @escaping (String) -> Void = { _ in }, onOpenInbox: @escaping () -> Void = {}, onSignInAgain: @escaping () -> Void
    ) {
        self.onOpenRequest = onOpenRequest
        self.onOpenInbox = onOpenInbox
        self.orgChart = orgChart
        self.tickets = tickets
        self.outcomes = outcomes
        self.budgets = budgets
        self.costs = costs
        self.talk = talk
        _page = page
        _unitToOpen = unitToOpen
        self.onOpenConversation = onOpenConversation
        self.onSignInAgain = onSignInAgain
    }

    /// What a member needs to offer "Talk to": nothing without the talk, or until the node has let the owner read the agents.
    private var talkEntry: TalkEntry? {
        guard let talk, talk.store.isAvailable else { return nil }
        return talk.entry { onOpenConversation(ConversationRoute(org: $0.org, team: $0.team, talkWith: $0.talkWith)) }
    }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                UnderlineTabs(
                    items: OrganizationPage.allCases, title: \.title,
                    label: Ja.Tabs.organization, selection: Binding(get: { page }, set: { unitToOpen = nil; page = $0 })
                )
                .padding(.horizontal, Theme.gutter)
                switch page {
                case .units:
                    UnitsPage(store: orgChart, tickets: tickets, outcomes: outcomes, budgets: budgets, talk: talkEntry, toOpen: $unitToOpen, onOpenRequest: onOpenRequest, onOpenInbox: onOpenInbox, onSignInAgain: onSignInAgain)
                case .costs:
                    CostsPage(store: costs, onSignInAgain: onSignInAgain)
                }
            }
            .navigationTitle(Ja.Tabs.organization)
            // Whether the tasks tab and the "Talk to" of a member are offered is known only after the node has answered the owner.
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
