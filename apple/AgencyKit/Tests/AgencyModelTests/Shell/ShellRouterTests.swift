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
        router.tab = .results
        router.open(try link(["type": "root", "org": "acme", "id": "h-1"]))
        #expect(router.tab == .desk && router.openItemID == nil)
    }

    @Test("a push for a team's node that is gone or back opens the desk, from any screen, and opens no request")
    func teamNodePush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .results
        router.open(try link(["type": "teamNode", "org": "acme", "team": "app", "teams": 2, "state": "gone"]))
        #expect(router.tab == .desk && router.openItemID == nil && router.openConversation == nil)
    }

    @Test("a push for a reply shows the conversations page of the organization screen and names the conversation to open, and opens no request on the desk")
    func replyPush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .results
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .organization && router.organizationPage == .talk, "from any screen, the conversations are where the reply is")
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        #expect(router.openItemID == nil, "a reply is not a request: it opens none on the desk")
    }

    @Test("a push for a reply that names no conversation shows the list of conversations, and names none")
    func replyListPush() throws {
        let router = ShellRouter(standing: .member)
        router.tab = .results
        router.open(try link(["type": "reply"]))
        #expect(router.tab == .organization && router.organizationPage == .talk)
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

    @Test("a viewer who does not have the organization screen is taken to the desk by a reply, and nothing is kept to open later")
    func replyForAGuest() throws {
        let router = ShellRouter(standing: .guest(GuestRef(member: nil, org: nil)))
        router.tab = .devices
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .desk && router.openConversation == nil)
        router.standing = .member
        #expect(router.openConversation == nil && router.tab == .desk, "a conversation does not open by itself when the screen becomes available")
    }

    @Test("a reply tapped before the node has said what the viewer is waits for it, and opens the conversation once the viewer is a member")
    func replyBeforeStanding() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .desk, "the organization screen is not offered yet")
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"), "the tap is kept")
        router.standing = .member
        #expect(router.tab == .organization && router.organizationPage == .talk)
        #expect(router.openConversation == ConversationRoute(org: "acme", team: "app", talkWith: "reviewer"))
        router.tab = .results
        router.standing = .member
        #expect(router.tab == .results, "it waited once: a later answer does not take the app back")
    }

    @Test("a reply tapped before the node has answered is dropped when the viewer turns out to be a guest")
    func replyBeforeStandingForAGuest() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.standing = .guest(GuestRef(member: "erin", org: "acme"))
        #expect(router.tab == .desk && router.openConversation == nil)
    }

    @Test("a reply tapped before the node has answered takes a viewer who turns out to be a guest to the desk, from any screen they are on")
    func replyBeforeStandingForAGuestOnDevices() throws {
        let router = ShellRouter(standing: .loading)
        router.tab = .devices
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        #expect(router.tab == .devices, "the tap waits: the screen the viewer is on stays until the node answers")
        router.standing = .guest(GuestRef(member: "erin", org: "acme"))
        #expect(router.tab == .desk && router.openConversation == nil)
    }

    @Test("a tab chosen while a reply waits for the node ends the wait: a late answer neither moves the app nor opens the conversation")
    func tabChosenWhileWaiting() throws {
        let router = ShellRouter(standing: .loading)
        router.open(try link(["type": "reply", "org": "acme", "team": "app", "talkWith": "reviewer"]))
        router.tab = .devices
        router.standing = .member
        #expect(router.tab == .devices, "the viewer's own choice is not taken back")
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
        #expect(router.tab == .devices && router.openConversation == nil)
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
        router.tab = .results
        router.open(banner(.request, .desk(itemID: "acme:app:r-1")))
        #expect(router.tab == .desk)
        #expect(router.openItemID == "acme:app:r-1")
    }

    @Test("a banner for a decision opens the desk and leaves no request open")
    func decisionBanner() {
        let router = ShellRouter(standing: .member)
        router.openItemID = "acme:app:r-1"
        router.tab = .devices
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

    @Test("a banner for a device opens the devices screen")
    func deviceBanner() {
        let router = ShellRouter(standing: .member)
        router.open(banner(.device, .devices))
        #expect(router.tab == .devices)
    }

    @Test("a tapped notification for a request opens it; for a device, the devices screen; for a decision, the desk")
    func notificationLinks() throws {
        let router = ShellRouter(standing: .member)
        router.open(try link(["org": "acme", "team": "app", "request": "r-7"]))
        #expect(router.tab == .desk)
        #expect(router.openItemID == "acme:app:r-7")
        router.open(try link(["type": "device"]))
        #expect(router.tab == .devices)
        router.tab = .results
        router.open(try link(["type": "decision", "org": "acme", "team": "app", "id": "dc-1"]))
        #expect(router.tab == .desk)
    }

    @Test("only the devices screen shows a device that asks by itself, so only there it makes no banner")
    func suppressed() {
        let router = ShellRouter(standing: .member)
        for tab in AppTab.allCases {
            router.tab = tab
            #expect(router.suppressedNewsKinds == (tab == .devices ? [.device] : []), "\(tab)")
        }
    }

    @Test("every tab has a title and a symbol")
    func tabs() {
        for tab in AppTab.allCases {
            #expect(!tab.title.isEmpty && !tab.symbol.isEmpty)
        }
        #expect(OrganizationPage.allCases.map(\.title) == [Ja.Tabs.orgChart, Ja.Tabs.tickets, Ja.Tabs.people, Ja.Talk.menu])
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
        router.tab = .overview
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
        router.tab = .devices
        router.openResults(of: "acme")
        #expect(router.tab == .desk && router.resultsOrg == nil)
        router.standing = .member
        #expect(router.resultsOrg == nil && router.tab == .desk)
    }

    @Test("the results opened on an org: the tab and the org, and the org stays until the results have taken it")
    func openResultsOnAnOrg() {
        let router = ShellRouter(standing: .member)
        router.tab = .organization
        router.openResults(of: "acme")
        #expect(router.tab == .results && router.resultsOrg == "acme")
        router.tab = .desk
        #expect(router.resultsOrg == "acme", "going elsewhere first does not take it: the results screen does")
    }
}
