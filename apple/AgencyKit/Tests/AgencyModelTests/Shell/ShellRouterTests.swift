import AgencyAPI
import AgencyKit
@testable import AgencyModel
import Foundation
import Testing

@MainActor
@Suite("ShellRouter")
struct ShellRouterTests {
    private func banner(_ kind: EventKind, _ destination: NewsDestination) -> NewsBanner {
        NewsBanner(kind: kind, text: "x", count: 1, destination: destination)
    }

    private func link(_ keys: [String: Any]) throws -> NotificationLink {
        try #require(NotificationLink(userInfo: ["agency": keys]))
    }

    @Test("it starts on the desk, with nothing to open, on the chart page")
    func start() {
        let router = ShellRouter(standing: .member)
        #expect(router.tab == .desk)
        #expect(router.openItemID == nil)
        #expect(router.organizationPage == .orgChart)
    }

    @Test("a push for a held root change opens the desk, from any screen, and opens no request")
    func rootPush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.open(try link(["type": "root", "org": "acme", "id": "h-1"]))
        #expect(router.tab == .desk && router.openItemID == nil)
    }

    @Test("a push for a team's node that is gone or back opens the desk, from any screen, and opens no request")
    func teamNodePush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.open(try link(["type": "teamNode", "org": "acme", "team": "app", "teams": 2, "state": "gone"]))
        #expect(router.tab == .desk && router.openItemID == nil && router.openConversation == nil)
    }

    @Test("a push for a reply shows the talk entry and names the conversation to open, and opens no request on the desk")
    func replyPush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .talk, "from any screen, the conversations are where the reply is")
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        #expect(router.openItemID == nil, "a reply is not a request: it opens none on the desk")
    }

    @Test("a push for a reply that names no conversation shows the list of conversations, and names none")
    func replyListPush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.open(try link(["type": "reply"]))
        #expect(router.tab == .talk)
        #expect(router.openConversation == nil && router.openItemID == nil)
    }

    @Test("a later reply replaces a conversation that was not taken yet, and a list request leaves none behind")
    func laterReply() throws {
        let router = ShellRouter(standing: .member)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.open(try link(["type": "reply", "org": "acme", "team": "web", "talkWith": "writer"]))
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "web", talkWith: "writer"))
        router.open(try link(["type": "reply"]))
        #expect(router.openConversation == nil, "the list is asked for: no earlier conversation opens over it")
    }

    @Test("a viewer who does not have the talk entry is taken to the desk by a reply, and nothing is kept to open later")
    func replyForAGuest() throws {
        let router = ShellRouter(standing: .guest(GuestRef(member: nil, org: nil)))
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .desk && router.openConversation == nil)
        router.standing = .member
        #expect(router.openConversation == nil && router.tab == .desk, "a conversation does not open by itself when the screen becomes available")
    }

    @Test("a reply tapped before the node has said what the viewer is waits for it, and opens the conversation once the viewer is a member")
    func replyBeforeStanding() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .desk, "the talk entry is not offered yet")
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"), "the tap is kept")
        router.standing = .member
        #expect(router.tab == .talk)
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        router.tab = .organization
        router.standing = .member
        #expect(router.tab == .organization, "it waited once: a later answer does not take the app back")
    }

    @Test("a reply tapped before the node has answered is dropped when the viewer turns out to be a guest")
    func replyBeforeStandingForAGuest() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.standing = .guest(GuestRef(member: "erin", org: "acme"))
        #expect(router.tab == .desk && router.openConversation == nil)
    }

    @Test("a tab chosen while a reply waits for the node ends the wait: a late answer neither moves the app nor opens the conversation")
    func tabChosenWhileWaiting() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.tab = .desk
        router.standing = .member
        #expect(router.tab == .desk, "the viewer's own choice is not taken back")
        #expect(router.openConversation == nil, "a conversation is not kept for a screen that will not be opened")
    }

    @Test("a write of the tab the viewer is already on ends the wait of a reply too: a late answer opens nothing")
    func sameTabWrittenWhileWaiting() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.tab = router.tab
        router.standing = .member
        #expect(router.tab == .desk, "the screen the viewer was on stays")
        #expect(router.openConversation == nil, "the wait ended with the write, so no conversation is kept")
    }

    @Test("a banner opened while a reply waits for the node ends the wait too")
    func bannerOpenedWhileWaiting() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.open(banner(.device, .devices))
        router.standing = .member
        #expect(router.tab == .settings && router.settings?.row == .devices && router.openConversation == nil, "the banner took the viewer to the settings: the wait is over")
    }

    @Test("a screen the viewer turns out not to have is left for the desk when the node says what the viewer is")
    func standingTakesAScreenAway() {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.standing = .guest(GuestRef(member: "erin", org: "acme"))
        #expect(router.tab == .desk)
    }

    @Test("a push that is not a reply leaves the conversations alone")
    func otherPushNoConversation() throws {
        let router = ShellRouter(standing: .member)
        router.open(try link(["type": "root", "org": "acme", "id": "h-1"]))
        router.open(try link(["org": "acme", "team": "app", "request": "r-1"]))
        #expect(router.openConversation == nil && router.organizationPage == .orgChart)
    }

    @Test("a banner for a request opens that request on the desk, from any screen")
    func requestBanner() {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.open(banner(.request, .desk(itemID: "acme:app:r-1")))
        #expect(router.tab == .desk)
        #expect(router.openItemID == "acme:app:r-1")
    }

    @Test("a banner for a decision opens the desk and leaves no request open")
    func decisionBanner() {
        let router = ShellRouter(standing: .member)
        router.openItemID = "acme:app:r-1"
        router.tab = .organization
        router.open(banner(.decision, .desk(itemID: nil)))
        #expect(router.tab == .desk)
        #expect(router.openItemID == nil)
    }

    @Test("a banner for a participant or blocked work opens the participants page of the organization tab, whichever page was open")
    func peopleBanner() {
        let router = ShellRouter(standing: .member)
        router.organizationPage = .orgChart
        router.open(banner(.participant, .people))
        #expect(router.tab == .organization)
        #expect(router.organizationPage == .people)
    }

    @Test("a banner for a device opens the devices row of the settings entry, from whatever screen is open")
    func deviceBanner() {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.open(banner(.device, .devices))
        #expect(router.tab == .settings && router.settings == SettingsOpen(row: .devices))
    }

    @Test("a tapped notification for a request opens it; for a device, the devices screen; for a decision, the desk")
    func notificationLinks() throws {
        let router = ShellRouter(standing: .member)
        router.open(try link(["org": "acme", "team": "app", "request": "r-7"]))
        #expect(router.tab == .desk)
        #expect(router.openItemID == "acme:app:r-7")
        router.open(try link(["type": "device"]))
        #expect(router.tab == .settings && router.settings == SettingsOpen(row: .devices), "the devices are a row of the settings entry")
        router.open(try link(["type": "decision", "org": "acme", "team": "app", "id": "dc-1"]))
        #expect(router.tab == .desk)
    }

    @Test("only the devices row of the settings shows a device that asks by itself, so only there it makes no banner")
    func suppressed() {
        let router = ShellRouter(standing: .member)
        #expect(router.suppressedNewsKinds.isEmpty)
        router.openSettings()
        #expect(router.suppressedNewsKinds.isEmpty, "the list of the settings does not show it")
        router.openSettings(row: .confirm)
        #expect(router.suppressedNewsKinds.isEmpty)
        router.openSettings(row: .devices)
        #expect(router.suppressedNewsKinds == [.device])
        router.settings = nil
        #expect(router.suppressedNewsKinds.isEmpty)
        for tab in AppTab.allCases {
            router.tab = tab
            #expect(router.suppressedNewsKinds.isEmpty, "\(tab)")
        }
    }

    @Test("every entry has a title and a symbol, the four are in the owner's order, and the organization holds the pages that are not entries")
    func tabs() {
        for tab in AppTab.allCases {
            #expect(!tab.title.isEmpty && !tab.symbol.isEmpty)
        }
        #expect(AppTab.allCases == [.desk, .talk, .organization, .settings])
        #expect(AppTab.allCases.map(\.title) == ["インボックス", "会話", "組織", "設定"])
        #expect(OrganizationPage.allCases.map(\.title) == [Ja.Tabs.orgChart, Ja.OrgUnits.title, Ja.Tabs.tickets, Ja.Tabs.people, Ja.Tabs.overview, Ja.Tabs.results])
    }

    @Test("the settings entry is the settings: it opens on the list, closes to the inbox, and forgets the row that was open")
    func settingsEntry() {
        let router = ShellRouter(standing: .member)
        router.openSettings()
        #expect(router.tab == .settings && router.settings == SettingsOpen())
        router.openSettings(row: .node)
        router.tab = .desk
        router.openSettings()
        #expect(router.settings == SettingsOpen(row: .node), "the row that was open is still open when the settings are shown again")
        router.closeSettings()
        #expect(router.tab == .desk && router.settings == nil)
        router.openSettings(row: .confirm)
        router.tab = .organization
        router.closeSettings()
        #expect(router.tab == .organization && router.settings == nil, "only the settings entry is left for the inbox")
    }

    @Test("a tap on the talk bubble of a card shows the conversation in the talk entry, and a viewer without the entry is taken to the desk")
    func cardOpensConversation() {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.showConversation(ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        #expect(router.tab == .talk && router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        let guest = ShellRouter(standing: .guest(GuestRef(member: nil, org: nil)))
        guest.showConversation(ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        #expect(guest.tab == .desk && guest.openConversation == nil)
    }

    // MARK: The links on a team's heading in the chart

    @Test("the desk opened on a team is that team's: the tab, and the team to show only")
    func openDeskOnATeam() {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.openDesk(on: TeamScope(org: "acme", team: "web"))
        #expect(router.tab == .desk && router.deskScope == TeamScope(org: "acme", team: "web"), "the scope is not lost by the tab it set")
    }

    @Test("the scope ends when the person goes to another screen, and when a request of any team is opened; a banner or a push for one does not keep it")
    func deskScopeEnds() throws {
        let router = ShellRouter(standing: .member)
        router.openDesk(on: TeamScope(org: "acme", team: "web"))
        router.tab = .talk
        #expect(router.deskScope == nil, "leaving the desk shows every team next time, as the web's address does")
        router.openDesk(on: TeamScope(org: "acme", team: "web"))
        router.open(try link(["org": "acme", "team": "app", "request": "r-1"]))
        #expect(router.tab == .desk && router.deskScope == nil && router.openItemID != nil, "a request of another team is shown among all")
        router.openDesk(on: TeamScope(org: "acme", team: "web"))
        router.open(banner(.request, .desk(itemID: "acme:app:r-1")))
        #expect(router.deskScope == nil)
    }

    @Test("the scope is cleared by the link that shows every team, and by nothing that keeps the desk open")
    func clearDeskScope() {
        let router = ShellRouter(standing: .member)
        router.openDesk(on: TeamScope(org: "acme", team: "web"))
        router.organizationPage = .people
        #expect(router.deskScope != nil, "a page of another tab does not clear it while it is not the desk's")
        router.clearDeskScope()
        #expect(router.deskScope == nil && router.tab == .desk)
    }

    @Test("a viewer who does not have the results is taken to the desk by a link to them, and no org is kept for the day they have them")
    func resultsForAGuest() {
        let router = ShellRouter(standing: .guest(GuestRef(member: "erin", org: "acme")))
        router.openResults(of: "acme")
        #expect(router.tab == .desk && router.resultsOrg == nil)
        router.standing = .member
        #expect(router.resultsOrg == nil && router.tab == .desk)
    }

    @Test("the results opened on an org: the results page of the organization and the org, and the org stays until the results have taken it")
    func openResultsOnAnOrg() {
        let router = ShellRouter(standing: .member)
        router.tab = .desk
        router.openResults(of: "acme")
        #expect(router.tab == .organization && router.organizationPage == .results && router.resultsOrg == "acme")
        router.tab = .desk
        #expect(router.resultsOrg == "acme", "going elsewhere first does not take it: the results screen does")
    }

    @Test("a unit opened from a link: the page of units of the organization and the unit, and the unit stays until the page has taken it")
    func openUnitOfAnOrg() {
        let router = ShellRouter(standing: .member)
        router.tab = .desk
        router.openUnit(org: "acme", unit: "app")
        #expect(router.tab == .organization && router.organizationPage == .units && router.unitToOpen == UnitRoute(org: "acme", unit: "app"))
        router.tab = .desk
        #expect(router.unitToOpen == UnitRoute(org: "acme", unit: "app"), "going elsewhere first does not take it: the page of units does")
    }

    @Test("a viewer who does not have the organization is taken to the desk by a link to a unit, and no unit is kept for the day they have it")
    func openUnitForAGuest() {
        let router = ShellRouter(standing: .guest(GuestRef(member: "erin", org: "acme")))
        router.openUnit(org: "acme", unit: "app")
        #expect(router.tab == .desk && router.unitToOpen == nil)
        router.standing = .member
        #expect(router.unitToOpen == nil && router.tab == .desk)
    }
}
