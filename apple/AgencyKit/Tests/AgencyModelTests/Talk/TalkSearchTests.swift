@testable import AgencyAPI
import AgencyProtocol
@testable import AgencyModel
import Foundation
import Testing

/// A node's search: it answers what is set for the words it is asked, and keeps the words it was asked.
private final class FakeSearch: TalkSearching, @unchecked Sendable {
    private let lock = NSLock()
    private var _asked: [String] = []
    var answers: [String: Result<ConversationList, Error>] = [:]
    var fallback: Result<ConversationList, Error> = .success(ConversationList(agents: [], unavailable: []))
    /// Words whose answer waits until `release(_:)`.
    var held: Set<String> = []
    private var gates: [String: CheckedContinuation<Void, Never>] = [:]

    var asked: [String] { lock.withLock { _asked } }

    func searchConversations(_ words: String) async throws -> ConversationList {
        lock.withLock { _asked.append(words) }
        if lock.withLock({ held.contains(words) }) { await withCheckedContinuation { c in lock.withLock { gates[words] = c } } }
        return try lock.withLock { answers[words] ?? fallback }.get()
    }

    var isHolding: Bool { lock.withLock { !gates.isEmpty } }
    func release(_ words: String) { lock.withLock { gates.removeValue(forKey: words) }?.resume() }
}

private func agent(_ talkWith: String, team: String = "ios", unread: Int? = nil, hit: String? = nil) -> TalkableAgent {
    TalkableAgent(
        org: "acme", team: team, teamLabel: team.uppercased(), talkWith: talkWith, label: talkWith.capitalized, isAwaitingReply: false, unread: unread,
        hit: hit.map { SearchHit(id: "e-1", at: try! JSONDecoder().decode(Instant.self, from: Data(#""2026-12-05T12:00:00Z""#.utf8)), kind: .reply, text: $0) }
    )
}

private func list(_ agents: [TalkableAgent]) -> ConversationList { ConversationList(agents: agents, unavailable: []) }

@Suite("TalkSearch")
@MainActor
struct TalkSearchTests {
    private let node = FakeSearch()
    private func search() -> TalkSearch { TalkSearch(source: node, pause: {}) }

    @Test("words typed are asked of the node once, trimmed, and the answer is the rows")
    func asks() async {
        node.answers["deploy"] = .success(list([agent("lead", hit: "the deploy failed")]))
        let search = search()
        search.update(typed: "  deploy ", isOffered: true)
        #expect(search.state == .searching)
        await search.settle()
        #expect(node.asked == ["deploy"])
        #expect(search.rows(listed: [])?.map(\.talkWith) == ["lead"])
        #expect(search.rows(listed: [])?.first?.hit?.text == "the deploy failed")
        search.update(typed: "deploy", isOffered: true)
        await search.settle()
        #expect(node.asked == ["deploy"], "the same words are not asked again")
    }

    @Test("nothing is asked for no words, white space, more than the node takes, or a node that has no search", arguments: ["", "   \n", String(repeating: "あ", count: 101)])
    func notAsked(typed: String) async {
        let search = search()
        search.update(typed: typed, isOffered: true)
        await search.settle()
        #expect(node.asked.isEmpty && search.state == .off)
        search.update(typed: "deploy", isOffered: false)
        await search.settle()
        #expect(node.asked.isEmpty && search.state == .off && search.rows(listed: [agent("lead")]) == nil, "without the capability the names are matched on this side")
    }

    @Test("words that are emptied again stop the search: nothing is asked for them, and the list is the one as it was read")
    func emptied() async {
        node.answers["deploy"] = .success(list([agent("lead")]))
        let search = search()
        search.update(typed: "deploy", isOffered: true)
        await search.settle()
        search.update(typed: "  ", isOffered: true)
        await search.settle()
        #expect(node.asked == ["deploy"] && search.state == .off)
        #expect(search.rows(listed: [agent("lead"), agent("swe-1")])?.count == 2)
    }

    @Test("an answer for words that are no longer typed is let go")
    func lateAnswer() async {
        node.held = ["dep"]
        node.answers["dep"] = .success(list([agent("old")]))
        node.answers["deploy"] = .success(list([agent("new")]))
        let search = search()
        search.update(typed: "dep", isOffered: true)
        while !node.isHolding { await Task.yield() }
        search.update(typed: "deploy", isOffered: true)
        await search.settle()
        node.release("dep")
        for _ in 0..<20 { await Task.yield() }
        #expect(search.rows(listed: [])?.map(\.talkWith) == ["new"])
    }

    @Test("while the node has not answered, the rows that were shown stay, and a failed search keeps them and says why; asking again can mend it")
    func staysAndFails() async {
        let listed = [agent("lead"), agent("swe-1")]
        node.answers["a"] = .success(list([agent("lead")]))
        node.answers["ab"] = .failure(NodeError.http(status: 502, message: nil))
        let search = search()
        #expect(search.rows(listed: listed) == nil, "before the field is first asked, nothing is offered yet")
        search.update(typed: "", isOffered: true)
        #expect(search.rows(listed: listed)?.count == 2)
        search.update(typed: "a", isOffered: true)
        await search.settle()
        #expect(search.rows(listed: listed)?.map(\.talkWith) == ["lead"])
        search.update(typed: "ab", isOffered: true)
        #expect(search.state == .searching && search.rows(listed: listed)?.map(\.talkWith) == ["lead"], "the last rows stay while asking")
        await search.settle()
        #expect(search.state == .failed("HTTP 502") && search.rows(listed: listed)?.map(\.talkWith) == ["lead"])
        node.answers["ab"] = .success(list([agent("swe-1")]))
        search.retry()
        await search.settle()
        #expect(search.rows(listed: listed)?.map(\.talkWith) == ["swe-1"])
    }

    @Test("a node that answers 404 is taken as one with no search: the names and teams are matched on this side")
    func unsupported() async {
        node.fallback = .failure(NodeError.http(status: 404, message: nil))
        let search = search()
        search.update(typed: "deploy", isOffered: true)
        await search.settle()
        #expect(search.state == .unsupported && search.rows(listed: [agent("lead")]) == nil)
    }

    @Test("a count the node gave after a mark is put in the rows of the results kept")
    func appliesUnread() async {
        node.answers["deploy"] = .success(list([agent("lead", unread: 3), agent("swe-1", unread: 1)]))
        let search = search()
        search.update(typed: "deploy", isOffered: true)
        await search.settle()
        search.apply(unread: 0, org: "acme", team: "ios", talkWith: "lead")
        #expect(search.rows(listed: [])?.map(\.unread) == [0, 1])
    }
}
