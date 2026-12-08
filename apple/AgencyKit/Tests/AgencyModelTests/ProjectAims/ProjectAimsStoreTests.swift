@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class Source: ProjectAimsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _answers: [Result<OrgDefinition, Error>] = []
    private var _reads = 0

    private var holds = false
    private var waiting: CheckedContinuation<Void, Never>?

    var reads: Int { lock.withLock { _reads } }
    var isWaiting: Bool { lock.withLock { waiting != nil } }
    /// The next read waits until `release()`.
    func holdNextRead() { lock.withLock { holds = true } }
    func release() {
        let open = lock.withLock { () -> CheckedContinuation<Void, Never>? in
            holds = false
            defer { waiting = nil }
            return waiting
        }
        open?.resume()
    }
    func queue(_ answers: Result<OrgDefinition, Error>...) { lock.withLock { _answers = answers } }

    func orgDefinition(org: String) async throws -> OrgDefinition {
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            let isHeld = lock.withLock { () -> Bool in
                guard holds else { return false }
                holds = false
                waiting = continuation
                return true
            }
            if !isHeld { continuation.resume() }
        }
        return try lock.withLock {
            _reads += 1
            return try (_answers.count > 1 ? _answers.removeFirst() : _answers[0]).get()
        }
    }
}

@MainActor
@Suite("Reading what the projects aim at")
struct ProjectAimsStoreTests {
    private let source = Source()

    private func definition(org: String = "acme") -> OrgDefinition { OrgDefinition(org: org, label: "Acme", departments: [], people: [], teams: []) }

    @Test("a bar until the definition is read, then the definition of the org that was asked")
    func states() async {
        source.queue(.success(definition()))
        let store = ProjectAimsStore(source: source)
        #expect(store.body(of: "acme") == .loading)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(definition()))
    }

    @Test("a read that failed with nothing read says so, is not asked again by a refresh, and is asked again by the way to read again, which is a bar until it answers")
    func failure() async {
        source.queue(.failure(NodeError.http(status: 500, message: "down")), .success(definition()))
        let store = ProjectAimsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .failed("down"))
        await store.refresh(org: "acme")
        #expect(source.reads == 1, "a poll would put the sentence back to waiting")
        source.holdNextRead()
        let reloading = Task { await store.reload(org: "acme") }
        for _ in 0..<10_000 where !source.isWaiting { await Task.yield() }
        #expect(store.body(of: "acme") == .loading, "a bar, and no longer the failure, while it reads again")
        source.release()
        await reloading.value
        #expect(store.body(of: "acme") == .answer(definition()))
        #expect(source.reads == 2)
    }

    @Test("a read that fails after one worked keeps the definition")
    func keeps() async {
        source.queue(.success(definition()), .failure(NodeError.http(status: 500, message: "down")))
        let store = ProjectAimsStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(definition()))
        #expect(source.reads == 2)
    }

    @Test("a definition of another org is not this org's: it is a failure, never an answer")
    func otherOrg() async {
        source.queue(.success(definition(org: "other")))
        let store = ProjectAimsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .failed(Ja.Failure.unreadable))
    }

    @Test("a read that was cancelled says nothing")
    func cancelled() async {
        source.queue(.failure(CancellationError()))
        let store = ProjectAimsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .loading)
    }
}
