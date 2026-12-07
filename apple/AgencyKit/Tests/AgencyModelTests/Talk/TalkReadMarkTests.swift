@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

private func agent(_ talkWith: String, team: String = "ios", unread: Int? = nil, hit: String? = nil) throws -> TalkableAgent {
    let hitField = hit.map { #","hit":{"id":"e-9","at":"2026-12-05T12:00:00Z","kind":"reply","text":"\#($0)"}"# } ?? ""
    let unreadField = unread.map { #","unread":\#($0)"# } ?? ""
    let json = #"{"org":"acme","team":"\#(team)","teamLabel":"\#(team.uppercased())","talkWith":"\#(talkWith)","label":"\#(talkWith.capitalized)","isAwaitingReply":false\#(unreadField)\#(hitField)}"#
    return try JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
}

@Suite("The read mark and the node's search, in the talk list")
@MainActor
struct TalkReadMarkTests {
    private let node = FakeTalkNode(devices: try! deviceList(key: "x"))

    private func store(capabilities: [String] = ["agentMessages", "conversationUnread", "conversationSearch"]) async throws -> TalkStore {
        node.capabilities = capabilities
        node.listAnswer = .success(ConversationList(agents: [try agent("lead", unread: 3), try agent("swe-1", unread: 1)], unavailable: []))
        let store = TalkStore(source: node, retry: .never)
        await store.refresh()
        return store
    }

    @Test("the capabilities the node lists say whether the search and the read mark are offered")
    func capabilities() async throws {
        let all = try await store()
        #expect(all.offersSearch && all.marksRead)
        let none = try await store(capabilities: ["agentMessages"])
        #expect(!none.offersSearch && !none.marksRead)
    }

    @Test("a mark is sent through the newest entry, and the node's count is put in that agent's row and no other")
    func marks() async throws {
        let store = try await store()
        node.markAnswer = .success(ReadMarked(unread: 0))
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        #expect(node.marks == ["acme/ios/lead through e-5"])
        #expect(store.agents.map(\.unread) == [0, 1])
    }

    @Test("one mark for each newest entry: the same entry is not sent twice, a newer one is")
    func onceForEachEntry() async throws {
        let store = try await store()
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-6")
        await store.markRead(org: "acme", team: "ios", talkWith: "swe-1", through: "e-5")
        #expect(node.marks == ["acme/ios/lead through e-5", "acme/ios/lead through e-6", "acme/ios/swe-1 through e-5"])
    }

    @Test("no mark is sent toward a node that does not list the capability")
    func noCapability() async throws {
        let store = try await store(capabilities: ["agentMessages"])
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        #expect(node.marks.isEmpty && store.agents.map(\.unread) == [3, 1])
    }

    @Test("a refusal (403) stops the marks for good, and the rows keep the counts the node gave")
    func guestRefused() async throws {
        let store = try await store()
        node.markAnswer = .failure(NodeError.http(status: 403, message: nil))
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        await store.markRead(org: "acme", team: "ios", talkWith: "swe-1", through: "e-7")
        #expect(node.marks == ["acme/ios/lead through e-5"] && store.agents.map(\.unread) == [3, 1])
    }

    @Test("an entry the node does not hold (404) is let go; any other failure is tried again for the same entry")
    func letGoAndRetried() async throws {
        let store = try await store()
        node.markAnswers = [.failure(NodeError.http(status: 404, message: nil)), .failure(NodeError.http(status: 502, message: nil)), .success(ReadMarked(unread: 0))]
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        #expect(node.marks.count == 1, "a 404 is let go: the same entry is not sent again")
        await store.markRead(org: "acme", team: "ios", talkWith: "swe-1", through: "e-5")
        await store.markRead(org: "acme", team: "ios", talkWith: "swe-1", through: "e-5")
        #expect(node.marks.count == 3 && store.agents.map(\.unread) == [3, 0], "a failure that may pass is sent again")
    }

    @Test("a mark that fails or answers nothing never stands a count in for the node's")
    func noCountOfItsOwn() async throws {
        let store = try await store()
        node.markAnswer = .failure(NodeError.http(status: 500, message: nil))
        await store.markRead(org: "acme", team: "ios", talkWith: "lead", through: "e-5")
        #expect(store.agents.map(\.unread) == [3, 1])
    }
}

@Suite("What a row says of a search hit and of new replies")
struct TalkRowSearchWordsTests {
    private let now = Date(timeIntervalSince1970: 1_796_000_000)

    @Test("a hit's words and its time stand in the row, and the count is the node's")
    func hitAndUnread() throws {
        let plain = TalkRowWords(of: try agent("lead", unread: 2), now: now)
        #expect(plain.unread == 2 && plain.hit == nil)
        let hit = TalkRowWords(of: try agent("lead", unread: 0, hit: "the deploy failed"), now: now)
        #expect(hit.unread == nil, "0 is no count in a row, and a missing number is none either")
        #expect(hit.hit == "the deploy failed" && hit.spoken.contains("the deploy failed"))
        #expect(TalkRowWords(of: try agent("lead"), now: now).unread == nil)
    }

    @Test("a row says its new replies to a screen reader")
    func spoken() throws {
        #expect(TalkRowWords(of: try agent("lead", unread: 3), now: now).spoken.contains(Ja.Inbox.newReplies(3)))
    }

    @Test("with the node's rows the words are the node's and only the chosen teams narrow them; without, the names and teams are matched here")
    func shown() throws {
        let listed = [try agent("lead"), try agent("swe-1"), try agent("designer", team: "web")]
        let named = [try agent("designer", team: "web", hit: "the deploy failed")]
        #expect(TalkList.shown(listed, named: named, by: TalkListFilter(query: "zzz")).map(\.talkWith) == ["designer"], "the typed words are not matched again here")
        #expect(TalkList.shown(listed, named: named, by: TalkListFilter(teams: ["acme/ios"])).isEmpty, "a chosen team narrows the node's rows")
        #expect(TalkList.shown(listed, named: nil, by: TalkListFilter(query: "swe")).map(\.talkWith) == ["swe-1"])
        #expect(TalkList.shown(listed, named: listed, by: TalkListFilter(teams: ["acme/web"])).map(\.talkWith) == ["designer"])
    }

    @Test("a hit and its words are read as the node wrote them")
    func wire() throws {
        let one = try agent("lead", hit: "…the deploy failed…")
        #expect(one.hit?.id == "e-9" && one.hit?.kind == .reply && one.hit?.text == "…the deploy failed…")
        #expect(try agent("lead").hit == nil)
        #expect(try JSONDecoder().decode(ReadMarked.self, from: Data(#"{"unread":4}"#.utf8)).unread == 4)
    }
}
