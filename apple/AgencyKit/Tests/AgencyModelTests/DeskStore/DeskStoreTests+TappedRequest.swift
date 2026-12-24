@testable import AgencyAPI
import AgencyKit
@testable import AgencyModel
import Foundation
import Testing

/// A tapped notification opens the request it is about, from every state the app can be in. What is tested is the chain the screen runs: the router takes the link, the desk
/// takes the request to open, and the desk is read a team at a time, so that what it shows while it reads is not yet what the node has.
extension DeskStoreTests {
    /// The states of the app a tap can find: the phone was locked or the app closed (nothing read yet), the app was left on another entry with the desk read before the request
    /// existed, and the app is open on a screen of settings.
    enum TapState: String, CaseIterable, CustomStringConvertible {
        case notRunning, background, foregroundElsewhere

        var description: String { rawValue }
        var tab: AppTab {
            switch self {
            case .notRunning: .desk
            case .background: .organization
            case .foregroundElsewhere: .settings
            }
        }
        /// Whether the desk had been read when the tap came.
        var hasEarlierRead: Bool { self != .notRunning }
    }

    private static let tapped = "r-tapped"
    private static let twoTeams = """
    {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[
    {"id":"app","label":"app","location":"local","viewer":"owner"},{"id":"web","label":"web","location":"local","viewer":"owner"}]}]}
    """

    /// `app` is the team of the tapped request, which it lists only once the request has arrived (a team's requests carry the team's own id, which the sample's view says is
    /// `app`); `web` is the other.
    private func readsTwoTeams(hasRequest: Bool) throws {
        source.set(me: .success(try JSONDecoder().decode(Me.self, from: Data(Self.twoTeams.utf8))))
        let withRequest = Teams.snapshot(addRequests: [Teams.request(id: Self.tapped, to: nil)])
        let without = Teams.snapshot()
        source.set { _, team in team == "app" && hasRequest ? withRequest : without }
    }

    private var link: NotificationLink { .request(RequestLink(org: "acme", team: "app", request: Self.tapped)!) }
    private var key: String { DeskItem.key(org: "acme", team: "app", request: Self.tapped) }

    /// What the desk screen does with what the router holds: it takes the request to open.
    private func take(_ router: ShellRouter, into selection: inout InboxSelection, from store: DeskStore) {
        if let id = router.openItemID { selection.name(id, among: store.items) }
        router.openItemID = nil
    }

    /// What the screen does at each change of the desk.
    private func settle(_ selection: inout InboxSelection, with store: DeskStore) {
        selection.keep(among: store.items, isReadEnded: store.hasReadEnded)
    }

    @Test("a tap on a notification of a request opens that request's detail, from each state of the app", arguments: TapState.allCases)
    func tapOpensTheRequest(state: TapState) async throws {
        let store = makeStore()
        #expect(!store.hasReadEnded, "a desk that has not been read has not ended a read")
        let router = ShellRouter(standing: .member)
        router.tab = state.tab
        if state.hasEarlierRead {
            try readsTwoTeams(hasRequest: false)
            await store.refresh()
            #expect(store.item(key) == nil, "the request is newer than the read")
        }

        // The request arrives, the owner taps its notification.
        try readsTwoTeams(hasRequest: true)
        router.open(link)
        #expect(router.tab == .desk && router.openItemID == key)
        var selection = InboxSelection()
        take(router, into: &selection, from: store)
        #expect(router.openItemID == nil && selection.itemID == key)

        // The desk is read again, a team at a time: `web` answers and `app`, which has the request, is the last.
        source.hold(team: "app")
        let reading = Task { await store.refresh() }
        await waitUntil { source.isHoldingTeam && !store.teams.isEmpty }
        settle(&selection, with: store)
        #expect(selection.itemID == key, "the team that has the request has not answered: the request is not let go of")
        #expect(selection.stack(in: .phone) == [key])

        source.releaseTeam()
        await reading.value
        settle(&selection, with: store)
        #expect(selection.itemID == key && store.item(key) != nil, "the request is open, and it is the node's")
        #expect(selection.stack(in: .phone) == [key], "one column shows its detail over the list")
    }

    @Test("a tap on the desk, which shows a read from before the request arrived, asks for the desk to be read")
    func tapOnTheDesk() async throws {
        try readsTwoTeams(hasRequest: false)
        let store = makeStore()
        await store.refresh()
        #expect(store.hasReadEnded)
        var selection = InboxSelection()
        selection.select(key, among: store.items)
        #expect(selection.isAbsent(from: store.items), "only a read can say whether it is the owner's")
        try readsTwoTeams(hasRequest: true)
        await store.refresh()
        settle(&selection, with: store)
        #expect(selection.itemID == key && !selection.isAbsent(from: store.items))
    }

    @Test("a read that failed has ended: the request is let go of, so that the inbox shows and not a blank detail")
    func tapWhenTheDeskCannotBeRead() async throws {
        source.set(me: .failure(NodeError.http(status: 503, message: "not ready")))
        let store = makeStore()
        var selection = InboxSelection()
        selection.select(key, among: store.items)
        settle(&selection, with: store)
        #expect(selection.itemID == key, "nothing was read yet")
        await store.refresh()
        #expect(store.hasReadEnded)
        settle(&selection, with: store)
        #expect(selection.itemID == nil)
    }

    @Test("a request the read ends without is let go of, and the inbox is what shows")
    func tapOnARequestThatIsGone() async throws {
        try readsTwoTeams(hasRequest: false)
        let store = makeStore()
        var selection = InboxSelection()
        selection.select(key, among: store.items)
        source.hold(team: "app")
        let reading = Task { await store.refresh() }
        await waitUntil { source.isHoldingTeam && !store.teams.isEmpty }
        settle(&selection, with: store)
        #expect(selection.itemID == key, "while the read is under way it may still be the node's")
        source.releaseTeam()
        await reading.value
        settle(&selection, with: store)
        #expect(selection.itemID == nil && selection.stack(in: .phone).isEmpty)
    }

    @Test("a named request that is not in the inbox after every team was read is said to be gone, decided or no longer the viewer's")
    func namedAndGoneSaysWhy() async throws {
        try readsTwoTeams(hasRequest: false)
        let store = makeStore()
        var selection = InboxSelection()
        selection.name(key, among: store.items)
        settle(&selection, with: store)
        #expect(selection.missingWords(isUnread: store.isReadFailing) == nil, "nothing is said before the read has ended")
        await store.refresh()
        settle(&selection, with: store)
        #expect(selection.itemID == nil)
        #expect(selection.missingWords(isUnread: store.isReadFailing) == Ja.Inbox.missing)
        // The empty stack that follows says nothing of it; a request picked in the inbox ends it.
        selection.follow(stack: [], in: .phone)
        #expect(selection.missingWords(isUnread: false) == Ja.Inbox.missing)
        selection.follow(stack: ["another"], in: .phone)
        #expect(selection.missingWords(isUnread: false) == nil)
    }

    @Test("a named request that is not there after a read in which a team could not be read is said to be perhaps in that team")
    func namedAndUnreadSaysWhy() async throws {
        try readsTwoTeams(hasRequest: false)
        let web = Teams.snapshot()
        source.set { _, team in
            if team == "app" { throw NodeError.http(status: 503, message: "no replica yet") }
            return web
        }
        let store = makeStore()
        var selection = InboxSelection()
        selection.name(key, among: store.items)
        await store.refresh()
        settle(&selection, with: store)
        #expect(selection.missingWords(isUnread: store.isReadFailing) == Ja.Inbox.missingUnread)
        // The team is read and has the request: what was said no longer holds.
        try readsTwoTeams(hasRequest: true)
        await store.refresh()
        settle(&selection, with: store)
        #expect(selection.missingWords(isUnread: store.isReadFailing) == nil)
    }

    @Test("a request picked in the inbox that leaves it is let go of without a word")
    func pickedAndGoneSaysNothing() async throws {
        try readsTwoTeams(hasRequest: true)
        let store = makeStore()
        await store.refresh()
        var selection = InboxSelection()
        selection.select(key, among: store.items)
        try readsTwoTeams(hasRequest: false)
        await store.refresh()
        settle(&selection, with: store)
        #expect(selection.itemID == nil && selection.missingWords(isUnread: store.isReadFailing) == nil)
    }

    @Test("a request that was in the inbox and is decided meanwhile is let go of at once, without waiting for the read to end")
    func decidedWhileOpen() async throws {
        try readsTwoTeams(hasRequest: true)
        let store = makeStore()
        await store.refresh()
        var selection = InboxSelection()
        selection.select(key, among: store.items)
        try readsTwoTeams(hasRequest: false)
        source.hold(team: "app")
        let reading = Task { await store.refresh() }
        await waitUntil { source.isHoldingTeam && !store.teams.isEmpty }
        settle(&selection, with: store)
        source.releaseTeam()
        await reading.value
        settle(&selection, with: store)
        #expect(selection.itemID == nil)
    }
}
