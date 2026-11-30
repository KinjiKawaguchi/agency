import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@MainActor
@Suite("What the inbox says over and on a card")
struct InboxWordsTests {
    @Test("the sentence over the inbox counts the requests and the changes to sign together, and the members who wait")
    func summary() {
        let items = Desk.openItems([Teams.team()])
        let situation = Situation(teams: [Teams.team()], items: items)
        #expect(situation.mine == 3)
        let none = InboxSummary(situation: situation, signatures: 0)
        #expect(none.requests == 3 && none.sentence == Ja.Inbox.summary(requests: 3, waiting: situation.waitingOnYou))
        let withSignatures = InboxSummary(situation: situation, signatures: 2)
        #expect(withSignatures.requests == 5 && withSignatures.sentence.contains("5 件"))
        #expect(withSignatures.waiting == situation.waitingOnYou)
    }

    private func request(_ id: String, blocks: [String] = [], thread: [String]? = nil, to: String? = nil) -> [String: Any] {
        var request: [String: Any] = [
            "id": id, "kind": "proposal", "title": "Pick a date", "context": "", "from": "lead", "createdAt": "2026-11-24T12:00:00Z", "blocks": blocks,
            "options": [], "answerWith": ["kind": "answer", "target": id],
        ]
        if let thread { request["thread"] = thread.enumerated().map { ["from": "lead", "text": "post \($0.offset)", "at": $0.element] } }
        if let to { request["to"] = to }
        return request
    }

    private func item(_ request: [String: Any], mine: Bool = true) -> DeskItem {
        let id = request["id"] as! String
        return Desk.openItems([Teams.team(mine: mine ? [id] : [], addRequests: [request])]).first { $0.request.id == id }!
    }

    @Test("a card says when the request last moved: the newest message of its thread, else when it was made")
    func lastMoved() {
        #expect(InboxCardWords.lastMoved(item(request("a"))).text == "2026-11-24T12:00:00Z")
        #expect(InboxCardWords.lastMoved(item(request("b", thread: ["2026-11-24T13:00:00Z", "2026-11-25T08:30:00Z"]))).text == "2026-11-25T08:30:00Z")
    }

    @Test("a card says who drafted it, and how many members cannot go on until it is decided")
    func line() {
        #expect(InboxCardWords.line(of: item(request("a"))) == "Lead から")
        #expect(InboxCardWords.line(of: item(request("b", blocks: ["backend", "frontend"]))) == "Lead から · メンバー 2 人が待っています")
    }

    @Test("a request of someone else says whose it is, and with no name it says it without one")
    func others() {
        #expect(InboxCardWords.line(of: item(request("a", to: "frontend"), mine: false)) == Ja.Inbox.othersWaiting("Frontend"))
        let unnamed = item(request("b"), mine: false)
        #expect(InboxCardWords.line(of: unnamed) == Ja.Inbox.othersWaitingUnnamed && !InboxCardWords.line(of: unnamed).contains("—"))
    }

    // MARK: A desk opened on one team

    private func store(rootChanges: [[String: Any]]) throws -> DeskStore {
        var me = try Fixture.object("me")
        me["rootChanges"] = rootChanges
        let source = DeskStoreTests.FakeSource()
        source.set(me: .success(try JSONDecoder().decode(Me.self, from: JSONSerialization.data(withJSONObject: me))))
        return DeskStore(
            source: source, signer: DeskStoreTests.FakeSigner(), outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: DeskStoreTests.FakeSubmitter()),
            storage: DeskStoreTests.MemoryStorage(), retry: .never
        )
    }

    private func change(_ id: String, org: String) -> [String: Any] {
        ["id": id, "org": org, "kind": "addMember", "member": "carol", "label": "Carol", "receivedAt": "2026-11-26T09:00:00Z"]
    }

    @Test("a desk opened on one team shows the changes to sign of that team's org, and the whole list when the account has no such team")
    func scopedSignatures() async throws {
        let store = try store(rootChanges: [change("c1", org: "acme"), change("c2", org: "harbor")])
        await store.refresh()
        #expect(store.signatures.map(\.id) == ["c1", "c2"])
        #expect(store.scopedSignatures(nil).count == 2)
        #expect(store.scopedSignatures(TeamScope(org: "acme", team: "app")).map(\.id) == ["c1"])
        #expect(store.scopedSignatures(TeamScope(org: "harbor", team: "site")).count == 2, "the account has no such team: every team is shown, and so is every change")
        #expect(store.scopedSignatures(TeamScope(org: "acme", team: "nothing-like-it")).count == 2, "a team the account does not have shows every team")
        #expect(store.signatures.first?.orgID == "acme")
    }
}
