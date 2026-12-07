#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The organization entry: the tree of units with the unit's page beside it.
public struct OrganizationScreen: View {
    private let orgChart: OrgChartStore
    private let unitPage: UnitPageKit
    private let talk: TalkKit?
    private let onOpenConversation: (ConversationRoute) -> Void
    private let onOpenRequest: (String) -> Void
    private let onOpenInbox: () -> Void
    private let onOpenTeamDesk: (TeamScope) -> Void
    private let onSignInAgain: () -> Void
    @Binding private var unitToOpen: UnitRoute?

    /// - Parameters:
    ///   - unitPage: the reads the tabs of a unit's page draw: the tasks, the numbers and the budgets.
    ///   - talk: the talk with agents; `nil` draws no "Talk to" on a member.
    ///   - unitToOpen: the unit a link names (the link 組織で見る of a conversation, a banner), which the page of units takes; the viewer's own choice of a page forgets it.
    ///   - onOpenConversation: shows a conversation, in the talk entry (a "Talk to" on a member).
    ///   - onOpenInbox: shows the inbox on every team (the link on the owner's own page).
    ///   - onOpenRequest: shows a request of the viewer in the inbox (the link on the page of a member who waits for their answer), by its desk key.
    ///   - onOpenTeamDesk: shows the requests of one team in the inbox (the link of a team's line on the 状態 tab).
    ///   - onSignInAgain: runs the Access sign-in again, when the session has ended.
    public init(
        orgChart: OrgChartStore, unitPage: UnitPageKit, talk: TalkKit? = nil,
        unitToOpen: Binding<UnitRoute?> = .constant(nil), onOpenConversation: @escaping (ConversationRoute) -> Void = { _ in },
        onOpenRequest: @escaping (String) -> Void = { _ in }, onOpenInbox: @escaping () -> Void = {},
        onOpenTeamDesk: @escaping (TeamScope) -> Void = { _ in }, onSignInAgain: @escaping () -> Void
    ) {
        self.onOpenRequest = onOpenRequest
        self.onOpenInbox = onOpenInbox
        self.onOpenTeamDesk = onOpenTeamDesk
        self.orgChart = orgChart
        self.unitPage = unitPage
        self.talk = talk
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
            UnitsPage(store: orgChart, unitPage: unitPage, talk: talkEntry, toOpen: $unitToOpen, onOpenRequest: onOpenRequest, onOpenInbox: onOpenInbox,
                       onOpenTeamDesk: onOpenTeamDesk, onSignInAgain: onSignInAgain)
            .navigationTitle(Ja.Tabs.organization)
            // Whether the tasks tab and the "Talk to" of a member are offered is known only after the node has answered the owner.
            .task {
                await unitPage.tickets.refresh()
                await unitPage.outcomes?.refresh()
                await talk?.store.refresh()
            }
            #if os(iOS)
            .navigationBarTitleDisplayMode(.inline)
            #endif
        }
    }
}
#endif
