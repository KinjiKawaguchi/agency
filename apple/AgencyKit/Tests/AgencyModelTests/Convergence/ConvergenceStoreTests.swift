@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class Source: ConvergenceSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _capabilities = ["convergence"]
    private var _answers: [Result<OrgConvergence, Error>] = []
    private var _reads = 0

    var reads: Int { lock.withLock { _reads } }
    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }
    func queue(_ answers: Result<OrgConvergence, Error>...) { lock.withLock { _answers = answers } }

    func about() async throws -> About { lock.withLock { About(capabilities: _capabilities) } }
    func orgConvergence(org: String) async throws -> OrgConvergence {
        try lock.withLock {
            _reads += 1
            return try (_answers.count > 1 ? _answers.removeFirst() : _answers[0]).get()
        }
    }
}

@MainActor
@Suite("Reading which version each node holds")
struct ConvergenceStoreTests {
    private let source = Source()

    private func answer(org: String = "acme", newest: Int = 7) -> OrgConvergence {
        OrgConvergence(org: org, newest: NewestVersion(version: newest), nodes: [])
    }

    @Test("until the node has been asked nothing is drawn; once it has answered, the versions of the org that was asked")
    func states() async {
        source.queue(.success(answer()))
        let store = ConvergenceStore(source: source)
        #expect(store.body(of: "acme") == .hidden)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer()))
        #expect(store.body(of: "other") == .hidden, "another org is not read")
    }

    @Test("a node that does not list the capability, and a viewer it is not for, get nothing, and the org is not asked again", arguments: [403, 404])
    func refused(status: Int) async {
        source.queue(.failure(NodeError.http(status: status, message: "no")))
        let store = ConvergenceStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        await store.reload(org: "acme")
        #expect(store.body(of: "acme") == .hidden && source.reads == 1)
    }

    @Test("a node without `convergence` is not asked for the versions at all")
    func noCapability() async {
        source.set(capabilities: ["projectProgress"])
        source.queue(.success(answer()))
        let store = ConvergenceStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .hidden && source.reads == 0)
    }

    @Test("a read that failed with nothing read says so and is not asked again by the poll, only by the owner's reload; a read that works then clears it")
    func failedThenReloaded() async {
        source.queue(.failure(NodeError.http(status: 500, message: "boom")), .success(answer()))
        let store = ConvergenceStore(source: source)
        await store.refresh(org: "acme")
        guard case .failed = store.body(of: "acme") else { Issue.record("the failure is told"); return }
        await store.refresh(org: "acme")
        #expect(source.reads == 1, "the poll does not put the sentence back to waiting")
        await store.reload(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer()) && source.reads == 2)
    }

    @Test("a read that fails after one worked keeps the versions that were read, and the next that works replaces them")
    func failureKeepsTheEarlierAnswer() async {
        source.queue(.success(answer()), .failure(NodeError.http(status: 500, message: "boom")))
        let store = ConvergenceStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer()) && store.entries["acme"]?.failure != nil && source.reads == 2)
        source.queue(.success(answer(newest: 8)))
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer(newest: 8)) && store.entries["acme"]?.failure == nil)
    }

    @Test("an answer about another org is a failed read, never this org's versions")
    func otherOrg() async {
        source.queue(.success(answer(org: "elsewhere")))
        let store = ConvergenceStore(source: source)
        await store.refresh(org: "acme")
        guard case .failed(let words) = store.body(of: "acme") else { Issue.record("a failed read"); return }
        #expect(words == Ja.Convergence.reason(.badAnswer))
    }

    @Test("a cancelled read says nothing and leaves the state as it was")
    func cancelled() async {
        source.queue(.failure(CancellationError()))
        let store = ConvergenceStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .loading)
    }
}
