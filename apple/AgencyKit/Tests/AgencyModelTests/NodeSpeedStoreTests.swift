@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class ScriptedMetrics: NodeSpeedSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _results: [Int: Result<Metrics, Error>] = [:]
    private var _asked: [Int] = []
    private var _hourBuckets: [Int: Bool] = [:]
    var asked: [Int] { lock.withLock { _asked } }
    /// For each period read, whether the buckets of its hours were asked for.
    var hourBuckets: [Int: Bool] { lock.withLock { _hourBuckets } }
    func set(_ days: Int, _ result: Result<Metrics, Error>) { lock.withLock { _results[days] = result } }
    func metrics(days: Int, hourBuckets: Bool) async throws -> Metrics {
        try lock.withLock { _asked.append(days); _hourBuckets[days] = hourBuckets; return try (_results[days] ?? .failure(NodeError.http(status: 500, message: nil))).get() }
    }
}

@MainActor
@Suite("Node speed store")
struct NodeSpeedStoreTests {
    private func answer(count: Int) -> Metrics {
        func instant(_ text: String) -> Instant { try! JSONDecoder().decode(Instant.self, from: Data("\"\(text)\"".utf8)) }
        var buckets = Array(repeating: 0, count: LatencySeries.bucketCount)
        buckets[2] = count
        let one = LatencySeries(kind: .serve, name: "GET /api/me", group: "desk", isInNodeRead: true, count: count, buckets: buckets)
        return Metrics(range: (instant("2026-11-24T10:00:00Z"), instant("2026-11-24T12:00:00Z")), generatedAt: instant("2026-11-24T11:30:00Z"), budget: Budget(inNodeReadP95Ms: 100), objectives: [], series: [one])
    }

    private func store(_ source: ScriptedMetrics) -> NodeSpeedStore { NodeSpeedStore(source: source) }

    @Test("a period can be read without being chosen: the settings ask for the last day, and the owner's choice of 7 days stays")
    func readWithoutChoosing() async {
        let source = ScriptedMetrics()
        for days in [1, 7] { source.set(days, .success(answer(count: 4))) }
        let store = store(source)
        await store.choose(days: 7)
        #expect(store.days == 7 && store.reading(forDays: 1) == .loading)
        await store.refresh(days: 1)
        #expect(store.days == 7, "the choice is the owner's")
        #expect(store.reading(forDays: 1) != .loading && store.reading(forDays: 7) != .loading)
        #expect(store.reading == store.reading(forDays: 7))
        #expect(source.asked == [7, 1])
    }

    @Test("the buckets of each hour are asked for with the hours of a period of up to 7 days, and not for a longer one, which has none")
    func hourBuckets() async {
        let source = ScriptedMetrics()
        for days in [1, 7, 30] { source.set(days, .success(answer(count: 4))) }
        let store = store(source)
        await store.refresh()
        await store.choose(days: 7)
        await store.choose(days: 30)
        #expect(source.hourBuckets == [1: true, 7: true, 30: false])
    }

    @Test("nothing is known before the node has answered, and a period is read once it is chosen")
    func firstRead() async {
        let source = ScriptedMetrics()
        source.set(1, .success(answer(count: 4)))
        source.set(7, .success(answer(count: 9)))
        let store = store(source)
        #expect(store.reading == .loading && store.readings.isEmpty && !store.isHidden && store.days == 1)
        await store.refresh()
        #expect(store.reading != .loading)
        await store.choose(days: 7)
        #expect(store.days == 7 && source.asked == [1, 7])
        guard case .complete(.ready(let speed), _) = store.reading else { Issue.record("should be ready"); return }
        #expect(speed.routeGroups.first?.row.count == 9, "the period shown is the period read")
    }

    @Test("a period nobody offers is not chosen, and the one already shown is not read again by choosing it")
    func choosing() async {
        let source = ScriptedMetrics()
        source.set(1, .success(answer(count: 4)))
        let store = store(source)
        await store.choose(days: 14)
        await store.choose(days: 1)
        #expect(store.days == 1 && source.asked.isEmpty)
    }

    @Test("a period not read yet has no answer, even when another has one: 7 days are not shown as 1")
    func perPeriod() async {
        let source = ScriptedMetrics()
        source.set(1, .success(answer(count: 4)))
        source.set(7, .failure(NodeError.http(status: 502, message: "down")))
        let store = store(source)
        await store.refresh()
        await store.choose(days: 7)
        #expect(store.reading == .unreadable(failures: [ReadFailure(why: "down")]), "the period asked has its own answer, and 1 day's is not shown for it")
        await store.choose(days: 1)
        #expect(store.reading.isReady)
    }

    @Test("the section is shown once any period has been read, whatever it came to, and a 403 is no answer")
    func isAnyPeriodRead() async {
        let source = ScriptedMetrics()
        let store = store(source)
        #expect(!store.isAnyPeriodRead)
        source.set(1, .failure(NodeError.http(status: 500, message: "boom")))
        await store.refresh()
        #expect(store.isAnyPeriodRead && store.reading == .unreadable(failures: [ReadFailure(why: "boom")]))
        let notOwner = ScriptedMetrics()
        notOwner.set(1, .failure(NodeError.http(status: 403, message: nil)))
        let other = self.store(notOwner)
        await other.refresh()
        #expect(!other.isAnyPeriodRead && other.isHidden, "nothing was drawn before it, and nothing is left behind")
    }

    @Test("403 hides the section for good, and nothing more is asked")
    func notTheOwner() async {
        let source = ScriptedMetrics()
        source.set(1, .failure(NodeError.http(status: 403, message: "owner only")))
        let store = store(source)
        await store.refresh()
        #expect(store.isHidden && store.reading == .loading)
        await store.refresh()
        await store.choose(days: 7)
        #expect(source.asked == [1])
    }

    @Test("404 says the node does not measure; 503 and a reading that is refused say it could not answer; the rest is a failure")
    func failures() async {
        let plain = NodeSpeedReading.unreadable(failures: [ReadFailure(why: NodeSpeedStore.noReason)])
        for (error, expected) in [
            (NodeError.http(status: 404, message: nil), NodeSpeedReading.complete(.unavailable)),
            (NodeError.http(status: 503, message: "busy"), plain),
            (NodeError.http(status: 503, message: nil), plain),
            (NodeError.unreadable("buckets"), plain),
            (NodeError.http(status: 500, message: "boom"), .unreadable(failures: [ReadFailure(why: "boom")])),
        ] {
            let source = ScriptedMetrics()
            source.set(1, .failure(error))
            let store = store(source)
            await store.refresh()
            #expect(store.reading == expected, Comment(rawValue: "\(error)"))
        }
    }

    @Test("what is shown stays when a refresh fails, and goes when the node answers again")
    func staysWhenFailing() async {
        let source = ScriptedMetrics()
        source.set(1, .success(answer(count: 4)))
        let store = store(source)
        await store.refresh()
        source.set(1, .failure(NodeError.http(status: 502, message: "down")))
        await store.refresh()
        #expect(store.reading.isReady)
        source.set(1, .failure(NodeError.http(status: 404, message: nil)))
        await store.refresh()
        #expect(store.reading.isReady, "a node that says it does not measure after it did is no answer worth showing over numbers")
        source.set(1, .success(answer(count: 8)))
        await store.refresh()
        guard case .complete(.ready(let speed), _) = store.reading else { Issue.record("should be ready"); return }
        #expect(speed.routeGroups.first?.row.count == 8)
    }

    @Test("a period whose read was cancelled has no reading, while the node has answered another: the heading stays and the numbers are not the other period's")
    func otherPeriodUnread() async {
        let source = ScriptedMetrics()
        source.set(1, .success(answer(count: 4)))
        source.set(7, .failure(CancellationError()))
        let store = store(source)
        await store.refresh()
        await store.choose(days: 7)
        #expect(store.reading == .loading && store.isAnyPeriodRead)
    }

    @Test("a read that is cancelled says nothing")
    func cancelled() async {
        let source = ScriptedMetrics()
        source.set(1, .failure(CancellationError()))
        let store = store(source)
        await store.refresh()
        #expect(store.reading == .loading)
    }
}
