@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

@Suite("TalkStore")
@MainActor
struct TalkStoreTests {
    private let node = FakeTalkNode(devices: try! deviceList(key: "x"))
    private let sample = conversationList(String(decoding: try! talkSample("conversation-list"), as: UTF8.self))

    private func store() -> TalkStore { TalkStore(source: node, retry: .never, now: { Date(timeIntervalSince1970: 1_795_521_600) }) }

    @Test("it reads the node's list: the agents newest first, the teams it could not read, and is offered once a read worked")
    func reads() async {
        node.listAnswer = .success(sample)
        let store = store()
        await store.refresh()
        #expect(store.isAvailable && store.hasAnswered && store.loading == .loaded)
        #expect(store.agents.map(\.talkWith) == ["lead", "swe-1", "designer"] && store.unavailable == [UnreadTeam(org: "acme", team: "ios")])
        #expect(store.readAt == Date(timeIntervalSince1970: 1_795_521_600))
        #expect(!store.saysNobodyTakesMessages, "a list with agents says nothing of nobody")
    }

    @Test("it says nobody takes messages only when the node read every team")
    func nobody() async {
        node.listAnswer = .success(ConversationList(agents: [], unavailable: []))
        let store = store()
        await store.refresh()
        #expect(store.saysNobodyTakesMessages)
        node.listAnswer = .success(ConversationList(agents: [], unavailable: [UnreadTeam(org: "acme", team: "ios")]))
        await store.refresh()
        #expect(!store.saysNobodyTakesMessages && store.unavailable.count == 1)
    }

    @Test("a node without the capability is not asked for the list, and the screen is not offered")
    func noCapability() async {
        node.capabilities = ["tickets"]
        let store = store()
        await store.refresh()
        #expect(!store.isAvailable && store.hasAnswered && !node.calls.contains("conversations"))
    }

    @Test("a member the node hosts is never asked for anything of it, what it says of itself included")
    func guest() async throws {
        var json = try #require(JSONSerialization.jsonObject(with: talkClientFixture("me")) as? [String: Any])
        json["guest"] = ["member": "carol", "org": "acme"]
        node.meAnswer = try JSONDecoder().decode(Me.self, from: JSONSerialization.data(withJSONObject: json))
        let store = store()
        await store.refresh()
        #expect(!store.isAvailable && !node.calls.contains("about") && !node.calls.contains("conversations"))
    }

    @Test("a refusal (403) or an org that is not theirs (404) leaves nothing to show, and says nothing", arguments: [403, 404])
    func refused(status: Int) async {
        node.listAnswer = .failure(NodeError.http(status: status, message: "no"))
        let store = store()
        await store.refresh()
        #expect(!store.isAvailable && store.hasAnswered && store.loading == .loaded && store.list == nil)
    }

    @Test("a node that is down fails the read with its reason, and a read that failed after one that worked does not take the screen away")
    func failure() async {
        node.listAnswer = .failure(NodeError.http(status: 503, message: "busy"))
        let store = store()
        await store.refresh()
        #expect(store.loading == .failed("busy") && !store.isAvailable && !store.hasAnswered)
        node.listAnswer = .success(sample)
        await store.refresh()
        node.listAnswer = .failure(NodeError.http(status: 503, message: "down"))
        await store.refresh()
        #expect(store.isAvailable && store.hasAnswered && store.loading == .failed("down") && store.agents.count == 3)
    }

    @Test("an ended sign-in is told as such, and asks for the sign-in again")
    func signInEnded() async {
        node.readFailure = NodeError.sessionExpired
        let store = store()
        await store.refresh()
        #expect(store.needsSignIn && store.loading == .failed(Ja.Desk.signInEnded))
    }

    @Test("an org's agent finds its conversation, in its own org only")
    func orgAgent() async {
        node.listAnswer = .success(sample)
        let store = store()
        await store.refresh()
        #expect(store.agent(orgAgent: "lead", in: "acme")?.talkWith == "lead")
        #expect(store.agent(orgAgent: "lead", in: "other") == nil && store.agent(orgAgent: "designer", in: "acme") == nil)
    }
}
