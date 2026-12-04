@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The talk list's search of the node, as the web's `useNodeSearch` works it: one call after a pause for what was typed, the rows from before kept while it has not answered,
/// and a node that has no such route handing the words back to the names-and-teams filter.
@MainActor
@Suite("The node's search of the talk list")
struct TalkSearchStoreTests {
    private final class Source: ConversationSearchSource, @unchecked Sendable {
        private let lock = NSLock()
        private var asked: [String] = []
        var answer: @Sendable (String) async throws -> ConversationList
        init(_ answer: @escaping @Sendable (String) async throws -> ConversationList) { self.answer = answer }
        var words: [String] { lock.withLock { asked } }
        func searchConversations(words: String) async throws -> ConversationList {
            lock.withLock { asked.append(words) }
            return try await answer(words)
        }
    }

    nonisolated private static func agent(_ label: String, team: String = "App", hit: String? = nil) throws -> TalkableAgent {
        let hitField = hit.map { #","hit":{"id":"r-1","at":"2026-11-29T12:00:00Z","kind":"reply","text":"\#($0)"}"# } ?? ""
        let json = #"{"org":"acme","team":"\#(team.lowercased())","teamLabel":"\#(team)","talkWith":"\#(label.lowercased())","label":"\#(label)","isAwaitingReply":false\#(hitField)}"#
        return try JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
    }

    nonisolated private static func list(_ agents: [TalkableAgent]) throws -> ConversationList { ConversationList(agents: agents, unavailable: []) }

    private func store(_ source: Source?, offered: Bool = true) -> TalkSearchStore {
        let store = TalkSearchStore(source: source, pause: .milliseconds(5))
        store.isOffered = offered
        return store
    }

    @Test("nothing is asked for words that are only white space, and a node that does not list the search is never asked")
    func nothingAsked() async throws {
        let source = Source { _ in try Self.list([]) }
        let offered = store(source)
        await offered.typed("   ")
        #expect(offered.status == .off && source.words.isEmpty)
        let notOffered = store(source, offered: false)
        await notOffered.typed("deploy")
        #expect(notOffered.status == .off && !notOffered.isNodeSearch && source.words.isEmpty)
    }

    @Test("the words are trimmed and asked once; the node's rows are what is shown, filtered by the chosen teams only")
    func found() async throws {
        let source = Source { _ in try Self.list([try Self.agent("Lead", hit: "the deploy"), try Self.agent("Designer", team: "Web")]) }
        let search = store(source)
        await search.typed("  deploy ")
        #expect(source.words == ["deploy"])
        let all = [try Self.agent("Lead"), try Self.agent("Designer", team: "Web"), try Self.agent("Other")]
        #expect(search.shown(of: all, by: TalkListFilter(query: "deploy")).map(\.label) == ["Lead", "Designer"])
        let app = TalkListFilter(query: "deploy", teams: [TalkList.teamKey(of: all[0])])
        #expect(search.shown(of: all, by: app).map(\.label) == ["Lead"])
        #expect(search.shown(of: all, by: app).first?.hit?.text == "the deploy")
    }

    @Test("words past the most the node takes are not asked")
    func tooLong() async throws {
        let source = Source { _ in try Self.list([]) }
        let search = store(source)
        await search.typed(String(repeating: "a", count: TalkSearchStore.mostCharacters + 1))
        #expect(search.status == .off && source.words.isEmpty)
        await search.typed(String(repeating: "a", count: TalkSearchStore.mostCharacters))
        #expect(source.words.count == 1)
    }

    @Test("a node with no such route (404) leaves the names and teams to be filtered here")
    func unsupported() async throws {
        let source = Source { _ in throw NodeError.http(status: 404, message: nil) }
        let search = store(source)
        await search.typed("lead")
        #expect(search.status == .unsupported && !search.isNodeSearch && search.line(for: "lead") == nil)
        let all = [try Self.agent("Lead"), try Self.agent("Designer", team: "Web")]
        #expect(search.shown(of: all, by: TalkListFilter(query: "lead")).map(\.label) == ["Lead"])
    }

    @Test("a failed search says why and keeps the rows from before; asking again can answer")
    func failedThenRetried() async throws {
        let calls = Counter()
        let source = Source { _ in
            if calls.next() == 1 { throw NodeError.http(status: 500, message: "node is down") }
            return try Self.list([try Self.agent("Lead", hit: "x")])
        }
        let search = store(source)
        let all = [try Self.agent("Lead"), try Self.agent("Designer")]
        await search.typed("x")
        #expect(search.status == .failed("node is down") && search.line(for: "x") == .failed("node is down"))
        #expect(search.shown(of: all, by: TalkListFilter(query: "x")).map(\.label) == ["Lead", "Designer"])
        #expect(!search.mayCallNoMatch)
        await search.retry()
        #expect(search.shown(of: all, by: TalkListFilter(query: "x")).map(\.label) == ["Lead"])
        #expect(search.mayCallNoMatch)
    }

    @Test("an answer that arrives after other words were typed is not used")
    func lateAnswer() async throws {
        let gate = Gate()
        let source = Source { words in
            if words == "old" { await gate.wait() }
            return try Self.list([try Self.agent(words == "old" ? "Old" : "New")])
        }
        let search = store(source)
        let first = Task { await search.typed("old") }
        while source.words.isEmpty { await Task.yield() }
        await search.typed("new")
        await gate.open()
        await first.value
        #expect(search.status == .found([try Self.agent("New")]))
    }

    @Test("clearing the words puts the list back as it was read")
    func cleared() async throws {
        let source = Source { _ in try Self.list([try Self.agent("Lead")]) }
        let search = store(source)
        await search.typed("lead")
        await search.typed("")
        #expect(search.status == .off)
        let all = [try Self.agent("Lead"), try Self.agent("Designer")]
        #expect(search.shown(of: all, by: .none).map(\.label) == ["Lead", "Designer"])
    }

    private final class Counter: @unchecked Sendable {
        private let lock = NSLock()
        private var count = 0
        func next() -> Int { lock.withLock { count += 1; return count } }
    }

    private actor Gate {
        private var isOpen = false
        private var waiting: [CheckedContinuation<Void, Never>] = []
        func wait() async { if isOpen { return }; await withCheckedContinuation { waiting.append($0) } }
        func open() { isOpen = true; waiting.forEach { $0.resume() }; waiting = [] }
    }
}
