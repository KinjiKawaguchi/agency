@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeNode: NodeFundingSource, @unchecked Sendable {
    private let lock = NSLock()
    private var answer: Result<Me, Error>
    private var count = 0
    private var gate: CheckedContinuation<Void, Never>?
    private var isHeld = false

    init(_ answer: Result<Me, Error>) { self.answer = answer }

    var reads: Int { lock.withLock { count } }
    var isWaiting: Bool { lock.withLock { gate != nil } }
    func set(_ next: Result<Me, Error>) { lock.withLock { answer = next } }
    func hold() { lock.withLock { isHeld = true } }
    func release() { lock.withLock { let waiting = gate; gate = nil; isHeld = false; return waiting }?.resume() }

    func me() async throws -> Me {
        let next: Result<Me, Error> = lock.withLock { count += 1; return answer }
        if lock.withLock({ isHeld }) { await withCheckedContinuation { continuation in lock.withLock { gate = continuation } } }
        return try next.get()
    }
}

private func me(funding: String) -> Me {
    let json = #"{"account":{"id":"alice","label":"Alice","fingerprint":"f"},"funding":\#(funding),"orgs":[]}"#
    return try! JSONDecoder().decode(Me.self, from: Data(json.utf8))
}

private let plan = #"{"id":"s","label":"Plan","kind":"subscription","windows":[]}"#

@MainActor
@Suite("NodeSubscriptionsStore")
struct NodeSubscriptionsStoreTests {
    @Test("says nothing of the sources until the node has answered: loading is not none")
    func loadingFirst() {
        let store = NodeSubscriptionsStore(source: FakeNode(.success(me(funding: "[]"))))
        guard case .loading = store.reading else { Issue.record("not loading before the first read"); return }
        #expect(store.summaries() == nil)
    }

    @Test("reads the sources the node gives, as summaries")
    func reads() async {
        let store = NodeSubscriptionsStore(source: FakeNode(.success(me(funding: "[\(plan)]"))))
        await store.refresh()
        #expect(store.reading.whole?.map(\.id) == ["s"])
        #expect(store.summaries()?.map(\.label) == ["Plan"])
    }

    @Test("a node that gives none is read as none, which is the whole and not loading")
    func none() async {
        let store = NodeSubscriptionsStore(source: FakeNode(.success(me(funding: "[]"))))
        await store.refresh()
        #expect(store.reading.whole?.isEmpty == true)
        #expect(store.summaries()?.isEmpty == true)
    }

    @Test("a read that fails before any has answered is unreadable, with the reason")
    func failsFirst() async {
        let store = NodeSubscriptionsStore(source: FakeNode(.failure(NodeError.http(status: 500, message: "boom"))))
        await store.refresh()
        guard case .unreadable(let failures) = store.reading else { Issue.record("not unreadable"); return }
        #expect(failures.count == 1 && !(failures.first?.why.isEmpty ?? true))
        #expect(store.summaries() == nil)
    }

    @Test("a refresh that fails leaves the sources that were read, with its reason, and the next one clears it")
    func refreshFails() async {
        let node = FakeNode(.success(me(funding: "[\(plan)]")))
        let store = NodeSubscriptionsStore(source: node)
        await store.refresh()
        node.set(.failure(NodeError.http(status: 503, message: "down")))
        await store.refresh()
        guard case .complete(let funding, let refreshFailed) = store.reading else { Issue.record("the sources were taken back"); return }
        #expect(funding.map(\.id) == ["s"] && refreshFailed != nil)
        node.set(.success(me(funding: "[\(plan)]")))
        await store.refresh()
        guard case .complete(_, let later) = store.reading else { Issue.record("not complete"); return }
        #expect(later == nil)
    }

    @Test("a read that is cancelled says nothing: what was there stays")
    func cancelled() async {
        let node = FakeNode(.success(me(funding: "[\(plan)]")))
        let store = NodeSubscriptionsStore(source: node)
        await store.refresh()
        node.set(.failure(CancellationError()))
        await store.refresh()
        guard case .complete(let funding, let refreshFailed) = store.reading else { Issue.record("the sources were taken back"); return }
        #expect(funding.count == 1 && refreshFailed == nil)
    }

    @Test("a read under way is waited for, not repeated")
    func oneAtATime() async {
        let node = FakeNode(.success(me(funding: "[\(plan)]")))
        node.hold()
        let store = NodeSubscriptionsStore(source: node)
        async let first: Void = store.refresh()
        while !node.isWaiting { await Task.yield() }
        async let second: Void = store.refresh()
        await Task.yield()
        node.release()
        _ = await (first, second)
        #expect(node.reads == 1)
    }
}
