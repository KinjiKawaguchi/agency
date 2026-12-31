@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Holds a read until it is opened.
private actor Gate {
    private var isOpen = false
    private var waiting: [CheckedContinuation<Void, Never>] = []

    func wait() async {
        if isOpen { return }
        await withCheckedContinuation { waiting.append($0) }
    }

    func open() {
        isOpen = true
        for continuation in waiting { continuation.resume() }
        waiting = []
    }
}

private final class Source: TimelinesSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _capabilities = ["timelines"]
    private var _answers: [Result<Timelines, Error>] = []
    private var _gate: Gate?
    private var _asked = 0

    /// How many times the timelines were asked for.
    var asked: Int { lock.withLock { _asked } }
    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }
    /// What the next reads answer, in order; the last one stands for every read after it.
    func queue(_ answers: Result<Timelines, Error>...) { lock.withLock { _answers = answers } }
    /// The next read waits for `gate`. Only that one: a read that should not have been made is counted and answered, not stuck.
    func holdNext(_ gate: Gate) { lock.withLock { _gate = gate } }

    func about() async throws -> About { lock.withLock { About(capabilities: _capabilities) } }
    func timelines(org: String, team: String) async throws -> Timelines {
        let gate = lock.withLock { () -> Gate? in
            _asked += 1
            defer { _gate = nil }
            return _gate
        }
        await gate?.wait()
        return try lock.withLock { try (_answers.count > 1 ? _answers.removeFirst() : _answers[0]).get() }
    }
}

@MainActor
@Suite("Reading a team's timelines")
struct TimelinesStoreTests {
    private let source = Source()
    private let app = TimelinesStore.Team(org: "acme", team: "app")
    private let down = NodeError.http(status: 503, message: "the view is not ready")

    private func answer(team: String = "app", agents: [String] = ["builder"]) -> Timelines {
        let time = Instant(Date(timeIntervalSince1970: 1_795_521_600))
        return Timelines(org: "acme", team: team, generatedAt: time, since: time, agents: agents.map { AgentTimeline(name: $0) })
    }

    /// Lets a read started in a task reach the node.
    private func untilAsked(_ count: Int) async throws {
        var waited = 0
        while source.asked < count && waited < 300 {
            try await Task.sleep(for: .milliseconds(10))
            waited += 1
        }
        try #require(source.asked == count)
    }

    @Test("reading again on the person's word shows a failure with nothing read as not read yet, and keeps what was read")
    func reloadWhileAsking() async throws {
        source.queue(.failure(down), .success(answer()))
        let store = TimelinesStore(source: source)
        await store.refresh(app)

        let first = Gate()
        source.holdNext(first)
        let again = Task { await store.reload(app) }
        try await untilAsked(2)
        #expect(store.reading(of: app) == .loading)
        await first.open()
        await again.value

        let second = Gate()
        source.holdNext(second)
        let onceMore = Task { await store.reload(app) }
        try await untilAsked(3)
        #expect(store.reading(of: app) == .complete(answer()))
        await second.open()
        await onceMore.value
    }

    @Test("a team is read once at a time")
    func oneAtATime() async throws {
        source.queue(.success(answer()))
        let store = TimelinesStore(source: source)
        let gate = Gate()
        source.holdNext(gate)
        let first = Task { await store.refresh(app) }
        try await untilAsked(1)
        await store.refresh(app)
        await store.reload(app)
        #expect(source.asked == 1)
        await gate.open()
        await first.value
        await store.refresh(app)
        #expect(source.asked == 2)
    }

    @Test("a team is loading until the node has answered for it")
    func states() async {
        source.queue(.success(answer()))
        let store = TimelinesStore(source: source)
        #expect(store.reading(of: app) == .loading)
        await store.refresh(app)
        #expect(store.reading(of: app) == .complete(answer()))
        #expect(store.reading(of: TimelinesStore.Team(org: "acme", team: "web")) == .loading, "another team is not read")
    }

    @Test("a node that does not list the capability has none, and one that lists it later is read")
    func absent() async {
        source.set(capabilities: [])
        source.queue(.success(answer()))
        let store = TimelinesStore(source: source)
        await store.refresh(app)
        #expect(store.reading(of: app) == nil)
        source.set(capabilities: ["timelines"])
        await store.refresh(app)
        #expect(store.reading(of: app) == .complete(answer()))
    }

    @Test("a first read that fails says so until a read answers", arguments: [403, 404, 503])
    func refusedOrDown(status: Int) async {
        source.queue(.failure(NodeError.http(status: status, message: "no")), .success(answer()))
        let store = TimelinesStore(source: source)
        await store.refresh(app)
        guard case .some(.unreadable) = store.reading(of: app) else {
            Issue.record("not unreadable: \(String(describing: store.reading(of: app)))")
            return
        }
        await store.reload(app)
        #expect(store.reading(of: app) == .complete(answer()))
    }

    @Test("a read that fails after an answer keeps it, and says that reading again failed")
    func kept() async {
        source.queue(.success(answer()), .failure(down), .success(answer(agents: ["builder", "reviewer"])))
        let store = TimelinesStore(source: source)
        await store.refresh(app)
        await store.refresh(app)
        guard case .some(.complete(let held, let why)) = store.reading(of: app) else {
            Issue.record("not an answer: \(String(describing: store.reading(of: app)))")
            return
        }
        #expect(held == answer() && why != nil)
        await store.refresh(app)
        #expect(store.reading(of: app) == .complete(answer(agents: ["builder", "reviewer"])))
    }

    @Test("an answer does not stay once the node refuses to show it", arguments: [403, 404])
    func refusedAfterAnswer(status: Int) async {
        source.queue(.success(answer()), .failure(NodeError.http(status: status, message: "no")))
        let store = TimelinesStore(source: source)
        await store.refresh(app)
        await store.refresh(app)
        guard case .some(.unreadable) = store.reading(of: app) else {
            Issue.record("not unreadable: \(String(describing: store.reading(of: app)))")
            return
        }
    }

    @Test("an answer about another team is not this team's")
    func otherTeam() async {
        source.queue(.success(answer(team: "web")))
        let store = TimelinesStore(source: source)
        await store.refresh(app)
        #expect(store.reading(of: app) == .unreadable(failures: [ReadFailure(why: Ja.AgentTimelines.failed)]))
    }

    @Test("a read that was cancelled says nothing")
    func cancelled() async {
        source.queue(.success(answer()), .failure(CancellationError()))
        let store = TimelinesStore(source: source)
        await store.refresh(app)
        await store.refresh(app)
        #expect(store.reading(of: app) == .complete(answer()))
    }
}
