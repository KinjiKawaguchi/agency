#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The organization tab: the org chart and the participants and work, behind a switch at the top, as the web client groups them.
public struct OrganizationScreen: View {
    private let orgChart: OrgChartStore
    private let people: PeopleStore
    private let tickets: TicketsStore
    private let onOpenDesk: () -> Void
    private let onOpenOverview: () -> Void
    private let onSignInAgain: () -> Void
    @Binding private var page: OrganizationPage

    /// - Parameters:
    ///   - tickets: the owner's screen of all the work; its page is offered only when the node lets the owner read it.
    ///   - page: the page shown; the shell sets it, for a banner that leads to the participants.
    ///   - onOpenDesk: shows the desk, for a team or a participant that waits on the viewer.
    ///   - onOpenOverview: shows the overview, for a team the chart opens.
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        orgChart: OrgChartStore, people: PeopleStore, tickets: TicketsStore, page: Binding<OrganizationPage>, onOpenDesk: @escaping () -> Void,
        onOpenOverview: @escaping () -> Void, onSignInAgain: @escaping () -> Void
    ) {
        self.orgChart = orgChart
        self.people = people
        self.tickets = tickets
        _page = page
        self.onOpenDesk = onOpenDesk
        self.onOpenOverview = onOpenOverview
        self.onSignInAgain = onSignInAgain
    }

    /// The page drawn, and the one the switch shows selected: the chosen one when it is on offer, else the org chart.
    private var shownPage: OrganizationPage { OrganizationPage.shown(page, isTicketsAvailable: tickets.isAvailable) }

    public var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                Picker(Ja.Tabs.organization, selection: Binding(get: { shownPage }, set: { page = $0 })) {
                    ForEach(OrganizationPage.pages(isTicketsAvailable: tickets.isAvailable), id: \.self) { Text($0.title).tag($0) }
                }
                .pickerStyle(.segmented)
                .padding(.horizontal, Theme.gutter)
                .padding(.vertical, 8)
                switch shownPage {
                case .orgChart:
                    OrgChartPage(store: orgChart, onOpenDesk: onOpenDesk, onOpenOverview: onOpenOverview, onSignInAgain: onSignInAgain)
                case .tickets:
                    TicketsPage(store: tickets, onSignInAgain: onSignInAgain)
                case .people:
                    PeoplePage(store: people, onOpenDesk: onOpenDesk, onSignInAgain: onSignInAgain)
                }
            }
            .navigationTitle(Ja.Tabs.organization)
            // Whether the tickets page is offered is known only after the node has answered the owner.
            .task { await tickets.refresh() }
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
        }
    }
}
#endif
