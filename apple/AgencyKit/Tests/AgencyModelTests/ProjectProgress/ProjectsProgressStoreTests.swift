@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class Source: ProjectsProgressSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _capabilities = ["projectProgress"]
    private var _answers: [Result<ProjectsProgress, Error>] = []
    private var _reads = 0
    private var holds = false
    private var waiting: [CheckedContinuation<Void, Never>] = []

    var reads: Int { lock.withLock { _reads } }
    /// The next read waits until `release()`, and only that one: every read that waits is let go at once.
    func holdNextRead() { lock.withLock { holds = true } }
    func release() {
        let open = lock.withLock { () -> [CheckedContinuation<Void, Never>] in
            holds = false
            defer { waiting = [] }
            return waiting
        }
        open.forEach { $0.resume() }
    }
    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }
    func queue(_ answers: Result<ProjectsProgress, Error>...) { lock.withLock { _answers = answers } }

    func about() async throws -> About { lock.withLock { About(capabilities: _capabilities) } }
    func projectsProgress(org: String) async throws -> ProjectsProgress {
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            let isHeld = lock.withLock { () -> Bool in
                guard holds else { return false }
                holds = false
                waiting.append(continuation)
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
@Suite("Reading how far each project moved")
struct ProjectsProgressStoreTests {
    private let source = Source()

    private func answer(org: String = "acme", counts: String = "[1,0,0,0,0]") -> ProjectsProgress {
        let json = #"{"org":"\#(org)","generatedAt":"2026-12-07T12:00:00Z","windowHours":[1,3,5,12,24],"projects":[{"team":"app","project":"app#1","counts":\#(counts),"lastAt":"2026-12-07T11:30:00Z","doneIn24Hours":0}],"unavailable":[]}"#
        return try! JSONDecoder().decode(ProjectsProgress.self, from: Data(json.utf8))
    }

    @Test("until the node has been asked the projects are drawn as the list is; once it has answered, the bars of the org that was asked")
    func states() async {
        source.queue(.success(answer()))
        let store = ProjectsProgressStore(source: source)
        #expect(store.body(of: "acme") == .plain)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer()))
        #expect(store.body(of: "other") == .plain, "another org is not read")
    }

    @Test("a node that does not list the capability, and a viewer it is not for, get the list as it is, and the org is not asked again", arguments: [403, 404])
    func refused(status: Int) async {
        source.queue(.failure(NodeError.http(status: status, message: "no")))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        await store.reload(org: "acme")
        #expect(store.body(of: "acme") == .plain && source.reads == 1)
    }

    @Test("a node without `projectProgress` is not asked for the progress at all")
    func noCapability() async {
        source.set(capabilities: ["tickets"])
        source.queue(.success(answer()))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .plain && source.reads == 0)
    }

    @Test("a read that failed with nothing read says so and is not asked again by the poll, only by the owner's reload; a read that works then clears it")
    func failedThenReloaded() async {
        source.queue(.failure(NodeError.http(status: 500, message: "boom")), .success(answer()))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        guard case .failed = store.body(of: "acme") else { Issue.record("the failure is told"); return }
        await store.refresh(org: "acme")
        #expect(source.reads == 1, "the poll does not put the sentence back to waiting")
        await store.reload(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer()) && source.reads == 2)
    }

    @Test("a reload after a failure puts the names and the waiting bars back until the node answers: the failure is not on screen while it is asked")
    func reloadWaits() async {
        source.queue(.failure(NodeError.http(status: 500, message: "boom")), .success(answer()))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        source.holdNextRead()
        let reading = Task { await store.reload(org: "acme") }
        await waitUntil { store.body(of: "acme") == .loading }
        #expect(store.body(of: "acme") == .loading)
        source.release()
        await reading.value
        #expect(store.body(of: "acme") == .answer(answer()))
    }

    @Test("a read that fails after one worked keeps the bars that were read")
    func failureKeepsTheEarlierAnswer() async {
        source.queue(.success(answer()), .failure(NodeError.http(status: 500, message: "boom")))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer()) && store.entries["acme"]?.failure != nil && source.reads == 2)
        source.queue(.success(answer(counts: "[2,0,0,0,0]")))
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .answer(answer(counts: "[2,0,0,0,0]")) && store.entries["acme"]?.failure == nil)
    }

    @Test("an answer about another org is a failed read, never this org's bars")
    func otherOrg() async {
        source.queue(.success(answer(org: "elsewhere")))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        guard case .failed(let words) = store.body(of: "acme") else { Issue.record("a failed read"); return }
        #expect(words == Ja.ProjectProgress.failed)
    }

    @Test("a cancelled read says nothing and leaves the state as it was")
    func cancelled() async {
        source.queue(.failure(CancellationError()))
        let store = ProjectsProgressStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "acme") == .loading)
    }
}
