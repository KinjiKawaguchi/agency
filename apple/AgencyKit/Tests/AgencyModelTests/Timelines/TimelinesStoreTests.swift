@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class Source: TimelinesSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _capabilities = ["timelines"]
    private var _answers: [Result<Timelines, Error>] = []

    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }
    /// What the next reads answer, in order; the last one stands for every read after it.
    func queue(_ answers: Result<Timelines, Error>...) { lock.withLock { _answers = answers } }

    func about() async throws -> About { lock.withLock { About(capabilities: _capabilities) } }
    func timelines(org: String, team: String) async throws -> Timelines {
        try lock.withLock { try (_answers.count > 1 ? _answers.removeFirst() : _answers[0]).get() }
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
