@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// The twin of `web/src/activity/stream.test.ts`, on the store that keeps what moved in the teams (agency#2288): rounds per team, where each read starts, what is new, and which team could not be read.
@MainActor
@Suite("The activity stream store")
struct ActivityStreamStoreTests {
    private let acme = StreamTeam(org: "acme", team: "app")
    private let site = StreamTeam(org: "acme", team: "site")

    private func instant(_ date: Date) -> Instant {
        try! JSONDecoder().decode(Instant.self, from: Data("\"\(ISO8601DateFormatter().string(from: date))\"".utf8))
    }

    private func event(_ id: String, _ date: Date) -> ActivityEvent {
        ActivityEvent(id: id, at: instant(date), kind: .itemAdded(ref: "app#\(id)", title: "T\(id)", assignee: nil, epic: nil))
    }

    private func make(
        _ source: FakeActivity, keep: Int = 1_000, timeout: TimeInterval = 3_600, sleep: @escaping @Sendable (TimeInterval) async throws -> Void = { try await Task.sleep(for: .seconds($0)) }
    ) -> ActivityStreamStore {
        var options = ActivityStreamStore.Options()
        options.keep = keep
        options.timeout = timeout
        return ActivityStreamStore(source: source, options: options, now: { [clock = source.clock] in clock.now }, sleep: sleep)
    }

    @Test("the first read goes back an hour and takes nothing of it for news")
    func firstRead() async {
        let source = FakeActivity()
        source.answer(acme, [event("a", source.clock.now.addingTimeInterval(-600))])
        let store = make(source)
        await store.refresh(teams: [acme])
        #expect(source.calls.map(\.since) == [source.clock.now.addingTimeInterval(-3_600)])
        #expect(store.events.map(\.event.id) == ["a"])
        #expect(store.fresh.isEmpty, "the first read is the past")
        #expect(store.pending.isEmpty)
    }

    @Test("then it reads from a second before the last event, keeps each event once, and calls the new ones fresh")
    func nextReads() async {
        let source = FakeActivity()
        let last = source.clock.now.addingTimeInterval(-600)
        source.answer(acme, [event("a", last)])
        let store = make(source)
        await store.refresh(teams: [acme])
        source.clock.advance(10)
        source.answer(acme, [event("a", last), event("b", source.clock.now.addingTimeInterval(-2))])
        await store.refresh(teams: [acme])
        #expect(source.calls.last?.since == instant(last).date.addingTimeInterval(-1))
        #expect(store.events.map(\.event.id) == ["a", "b"], "a was given again and is kept once")
        #expect(store.fresh.map(\.event.id) == ["b"])
        source.clock.advance(3)
        await store.refresh(teams: [acme])
        #expect(store.fresh.isEmpty, "news is news for three seconds")
    }

    @Test("two teams that answered together are both fresh, and each event is tagged with its team")
    func twoTeams() async {
        let source = FakeActivity()
        let store = make(source)
        await store.refresh(teams: [acme, site])
        source.clock.advance(10)
        source.answer(acme, [event("a", source.clock.now.addingTimeInterval(-1))])
        source.answer(site, [event("s", source.clock.now.addingTimeInterval(-1))])
        await store.refresh(teams: [acme, site])
        #expect(Set(store.fresh.map(\.id)) == ["acme/app/a", "acme/site/s"])
    }

    @Test("a read that the node cut is asked again from where it stopped, up to five times a round")
    func truncated() async {
        let source = FakeActivity()
        let base = source.clock.now.addingTimeInterval(-900)
        source.answer(acme, [event("a", base)], truncated: true)
        source.answer(acme, [event("b", base.addingTimeInterval(60))], truncated: true)
        source.answer(acme, [event("c", base.addingTimeInterval(120))])
        let store = make(source)
        await store.refresh(teams: [acme])
        #expect(store.events.map(\.event.id) == ["a", "b", "c"])
        #expect(source.calls.dropFirst().map(\.since) == [instant(base).date.addingTimeInterval(-1), instant(base.addingTimeInterval(60)).date.addingTimeInterval(-1)])
        let endless = FakeActivity()
        for index in 0..<8 { endless.answer(acme, [event("e\(index)", endless.clock.now.addingTimeInterval(Double(-100 + index)))], truncated: true) }
        await make(endless).refresh(teams: [acme])
        #expect(endless.calls.count == 5)
    }

    @Test("a team that could not be read is named, keeps what it has, and recovers")
    func failsAndRecovers() async {
        let source = FakeActivity()
        source.answer(acme, [event("a", source.clock.now.addingTimeInterval(-60))])
        source.answer(site, [event("s", source.clock.now.addingTimeInterval(-60))])
        let store = make(source)
        await store.refresh(teams: [acme, site])
        source.fail(site, status: 500)
        await store.refresh(teams: [acme, site])
        #expect(store.failing == ["acme/site"])
        #expect(store.neverRead.isEmpty, "it was read once")
        #expect(Set(store.events.map(\.event.id)) == ["a", "s"])
        await store.refresh(teams: [acme, site])
        #expect(store.failing.isEmpty)
    }

    @Test("a team that failed and then says its node does not report activity is no longer failing")
    func failedThenUnreported() async {
        let source = FakeActivity()
        source.fail(acme, status: 500)
        source.fail(acme, status: 404)
        let store = make(source)
        await store.refresh(teams: [acme])
        #expect(store.failing == ["acme/app"])
        await store.refresh(teams: [acme])
        #expect(store.failing.isEmpty && store.unreported == ["acme/app"])
    }

    @Test("the events of two teams are kept in the order of their times, whichever answered first")
    func ordered() async {
        let source = FakeActivity()
        let now = source.clock.now
        source.answer(acme, [event("late", now.addingTimeInterval(-10))])
        let store = make(source)
        await store.refresh(teams: [acme])
        source.answer(site, [event("early", now.addingTimeInterval(-20))])
        await store.refresh(teams: [acme, site])
        #expect(store.events.map(\.event.id) == ["early", "late"])
    }

    @Test("events at the same time keep the order the node gave them")
    func ties() async {
        let source = FakeActivity()
        let at = source.clock.now.addingTimeInterval(-10)
        source.answer(acme, [event("a", at), event("b", at), event("c", at)])
        let store = make(source)
        await store.refresh(teams: [acme])
        #expect(store.events.map(\.event.id) == ["a", "b", "c"])
    }

    @Test("an answer with no event moves where the next read starts to the time of the answer")
    func emptyAnswer() async {
        let source = FakeActivity()
        let store = make(source)
        await store.refresh(teams: [acme])
        let answered = source.clock.now
        source.clock.advance(10)
        await store.refresh(teams: [acme])
        #expect(source.calls.last?.since == answered.addingTimeInterval(-1))
    }

    @Test("a team that has never been read is neither late nor empty: it is named")
    func neverRead() async {
        let source = FakeActivity()
        source.fail(acme, status: 500)
        let store = make(source)
        await store.refresh(teams: [acme, site])
        #expect(store.neverRead == ["acme/app"])
        #expect(store.pending.isEmpty, "the first read of each has answered, whatever it said")
    }

    @Test("the teams not read yet are pending until their first answer")
    func pending() async {
        let source = FakeActivity()
        let gate = Gate()
        source.wait(site, gate)
        let store = make(source)
        let round = Task { await store.refresh(teams: [acme, site]) }
        await source.until { store.pending == ["acme/site"] }
        await gate.open()
        await round.value
        #expect(store.pending.isEmpty)
    }

    @Test("only the most recent events are kept")
    func keepsRecent() async {
        let source = FakeActivity()
        let now = source.clock.now
        source.answer(acme, (0..<5).map { event("e\($0)", now.addingTimeInterval(Double(-500 + $0 * 10))) })
        let store = make(source, keep: 3)
        await store.refresh(teams: [acme])
        #expect(store.events.map(\.event.id) == ["e2", "e3", "e4"])
    }

    @Test("a team whose node refuses the viewer is asked once, and is said to be unreadable, not late")
    func refused() async {
        let source = FakeActivity()
        source.fail(acme, status: 403)
        let store = make(source)
        await store.refresh(teams: [acme])
        await store.refresh(teams: [acme])
        await store.refresh(teams: [acme])
        #expect(source.calls.count == 1)
        #expect(store.failing == ["acme/app"] && store.neverRead == ["acme/app"] && store.unreported.isEmpty)
    }

    @Test("a team that failed in another way is asked again in every round")
    func failedAgain() async {
        let source = FakeActivity()
        source.fail(acme, status: 503)
        let store = make(source)
        for _ in 0..<3 { await store.refresh(teams: [acme]) }
        #expect(source.calls.count == 3)
    }

    @Test("a team whose node does not report activity says nothing, and is asked again every sixth round")
    func unreported() async {
        let source = FakeActivity()
        source.fail(acme, status: 404)
        let store = make(source)
        await store.refresh(teams: [acme])
        #expect(store.unreported == ["acme/app"] && store.failing.isEmpty && store.neverRead.isEmpty && store.pending.isEmpty)
        for _ in 0..<4 { await store.refresh(teams: [acme]) }
        #expect(source.calls.count == 1, "rounds two to five do not ask")
        await store.refresh(teams: [acme])
        #expect(source.calls.count == 2, "the sixth does")
        source.answer(acme, [])
        for _ in 0..<6 { await store.refresh(teams: [acme]) }
        #expect(store.unreported.isEmpty, "it reports now")
    }

    @Test("a read that never answers is a failure of that team after the time it may take, and the next round reads it again")
    func hangs() async {
        let source = FakeActivity()
        source.hang(acme)
        let asked = Durations()
        let store = make(source, timeout: 7) { asked.add($0) }
        await store.refresh(teams: [acme])
        #expect(asked.all == [7], "the read is given the time it may take, and the timer says when it is over")
        #expect(store.failing == ["acme/app"] && store.neverRead == ["acme/app"] && store.pending.isEmpty)
        source.answer(acme, [event("a", source.clock.now.addingTimeInterval(-60))])
        await store.refresh(teams: [acme])
        #expect(source.calls.count == 2)
    }

    @Test("what comes after a long gap between two rounds is the past, not news")
    func gap() async {
        let source = FakeActivity()
        let store = make(source)
        await store.refresh(teams: [acme])
        source.clock.advance(61)
        source.answer(acme, [event("late", source.clock.now.addingTimeInterval(-30))])
        await store.refresh(teams: [acme])
        #expect(store.events.map(\.event.id) == ["late"] && store.fresh.isEmpty)
        source.clock.advance(60)
        source.answer(acme, [event("soon", source.clock.now.addingTimeInterval(-1))])
        await store.refresh(teams: [acme])
        #expect(store.fresh.map(\.event.id) == ["soon"], "sixty seconds is not more than six intervals")
    }

    @Test("pruning the ids does not show an event twice")
    func pruning() async {
        let source = FakeActivity()
        let now = source.clock.now
        let all = (0..<10).map { event("e\($0)", now.addingTimeInterval(Double(-500 + $0 * 10))) }
        source.answer(acme, all)
        let store = make(source, keep: 3)
        await store.refresh(teams: [acme])
        source.answer(acme, Array(all.suffix(3)))
        await store.refresh(teams: [acme])
        #expect(store.events.map(\.event.id) == ["e7", "e8", "e9"])
        #expect(store.fresh.isEmpty, "an event kept is not new again")
        #expect(store.rememberedCount == 3, "the ids of the events kept, once the ones remembered are more than twice as many")
    }

    @Test("the ids remembered are cut down to the events kept only past twice as many")
    func pruneBoundary() async {
        for (count, remembered) in [(6, 6), (7, 3)] {
            let source = FakeActivity()
            let now = source.clock.now
            source.answer(acme, (0..<count).map { event("e\($0)", now.addingTimeInterval(Double(-500 + $0 * 10))) })
            let store = make(source, keep: 3)
            await store.refresh(teams: [acme])
            #expect(store.rememberedCount == remembered, "\(count) events")
        }
    }

    @Test("each team is read on its own: one that is slow to answer holds back no other")
    func independent() async {
        let source = FakeActivity()
        let gate = Gate()
        source.wait(acme, gate)
        source.answer(acme, [event("a", source.clock.now.addingTimeInterval(-60))])
        source.answer(site, [event("s", source.clock.now.addingTimeInterval(-60))])
        let store = make(source)
        let round = Task { await store.refresh(teams: [acme, site]) }
        await source.until { store.events.map(\.event.id) == ["s"] }
        #expect(store.pending == ["acme/app"])
        await gate.open()
        await round.value
        #expect(Set(store.events.map(\.event.id)) == ["a", "s"])
    }

    @Test("a team the account no longer lists is dropped with its events")
    func dropped() async {
        let source = FakeActivity()
        source.answer(acme, [event("a", source.clock.now.addingTimeInterval(-60))])
        source.answer(site, [event("s", source.clock.now.addingTimeInterval(-60))])
        let store = make(source)
        #expect(store.followed.isEmpty, "none is followed before the first round")
        await store.refresh(teams: [acme, site])
        #expect(store.followed == ["acme/app", "acme/site"])
        await store.refresh(teams: [acme])
        #expect(store.followed == ["acme/app"])
        #expect(store.events.map(\.id) == ["acme/app/a"])
        #expect(store.rememberedCount == 1, "its ids go too")
        #expect(source.calls.filter { $0.key == "acme/site" }.count == 1)
    }

    @Test("a team dropped while it is being read is not failing, refused or read afterwards: what the read came to is no one's")
    func droppedWhileRead() async {
        let source = FakeActivity()
        let gate = Gate()
        source.wait(site, gate)
        source.fail(site, status: 403)
        let store = make(source)
        let round = Task { await store.refresh(teams: [acme, site]) }
        await source.until { store.pending == ["acme/site"] && source.calls.contains { $0.key == "acme/site" } }
        await store.refresh(teams: [acme])
        await gate.open()
        await round.value
        #expect(store.failing.isEmpty && store.neverRead.isEmpty && store.unreported.isEmpty, "nothing is said of a team that is not followed")
        await store.refresh(teams: [acme, site])
        #expect(source.calls.filter { $0.key == "acme/site" }.count == 2, "its 403 was not kept: it is asked again as a team that was never refused")
        #expect(store.failing.isEmpty && store.pending.isEmpty)
    }

    @Test("a read records only into the feed it began on: one that ends after its team was dropped and listed again changes nothing of the new feed")
    func staleRead() async {
        let source = FakeActivity()
        let first = Gate()
        let second = Gate()
        source.wait(site, first)
        source.wait(site, second)
        source.fail(site, status: 403)
        source.answer(site, [event("s", source.clock.now.addingTimeInterval(-60))])
        let store = make(source)
        let oldRound = Task { await store.refresh(teams: [acme, site]) }
        await source.until { source.calls.filter { $0.key == "acme/site" }.count == 1 }
        await store.refresh(teams: [acme])
        let newRound = Task { await store.refresh(teams: [acme, site]) }
        await source.until { source.calls.filter { $0.key == "acme/site" }.count == 2 }
        await first.open()
        await oldRound.value
        #expect(store.failing.isEmpty && store.neverRead.isEmpty, "the old read's 403 is not the new feed's")
        await store.refresh(teams: [acme, site])
        #expect(source.calls.filter { $0.key == "acme/site" }.count == 2, "the new feed is still being read: the old read did not clear its mark, so no third read starts")
        #expect(store.pending == ["acme/site"] && store.events.isEmpty, "nothing of the old read is kept in the new feed")
        await second.open()
        await newRound.value
        #expect(store.events.map(\.event.id) == ["s"] && store.pending.isEmpty && store.failing.isEmpty)
        await store.refresh(teams: [acme, site])
        #expect(source.calls.filter { $0.key == "acme/site" }.count == 3, "the 403 of the old read was not kept: the team is asked again")
    }

    @Test("an old read that answers after its team was listed again keeps nothing in the new feed: the event it saw is still new there")
    func staleAnswer() async {
        let source = FakeActivity()
        let first = Gate()
        let second = Gate()
        let old = event("o", source.clock.now.addingTimeInterval(-60))
        source.wait(site, first)
        source.wait(site, second)
        source.answer(site, [old])
        source.answer(site, [old])
        let store = make(source)
        let oldRound = Task { await store.refresh(teams: [acme, site]) }
        await source.until { source.calls.filter { $0.key == "acme/site" }.count == 1 }
        await store.refresh(teams: [acme])
        let newRound = Task { await store.refresh(teams: [acme, site]) }
        await source.until { source.calls.filter { $0.key == "acme/site" }.count == 2 }
        await first.open()
        await oldRound.value
        #expect(store.events.isEmpty, "what the old read saw is no one's")
        await second.open()
        await newRound.value
        #expect(store.events.map(\.event.id) == ["o"], "the new read keeps the event: the old one did not mark it seen in the new feed")
    }

    @Test("a read that was cancelled says nothing of the team")
    func cancelled() async {
        let source = FakeActivity()
        source.hang(acme)
        let store = make(source)
        let round = Task { await store.refresh(teams: [acme]) }
        await source.until { source.calls.count == 1 }
        round.cancel()
        await round.value
        #expect(store.failing.isEmpty && store.neverRead.isEmpty)
        #expect(store.pending == ["acme/app"], "it has not answered")
    }

    @Test("a round asked for while the team is still being read is not a second read")
    func notTwice() async {
        let source = FakeActivity()
        let gate = Gate()
        source.wait(acme, gate)
        let store = make(source)
        let first = Task { await store.refresh(teams: [acme]) }
        await source.until { source.calls.count == 1 }
        await store.refresh(teams: [acme])
        #expect(source.calls.count == 1)
        await gate.open()
        await first.value
    }
}

/// The waits a read was given: the wait is over at once, so that a test needs no clock.
private final class Durations: @unchecked Sendable {
    private let lock = NSLock()
    private var durations: [TimeInterval] = []
    var all: [TimeInterval] { lock.withLock { durations } }
    func add(_ seconds: TimeInterval) { lock.withLock { durations.append(seconds) } }
}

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

private final class Clock: @unchecked Sendable {
    private let lock = NSLock()
    private var current = Date(timeIntervalSince1970: 1_796_000_000)
    var now: Date { lock.withLock { current } }
    func advance(_ seconds: TimeInterval) { lock.withLock { current = current.addingTimeInterval(seconds) } }
}

/// A node that answers what it is told, team by team, in order; with nothing told, an empty answer.
private final class FakeActivity: ActivitySource, @unchecked Sendable {
    enum Step {
        case answer([ActivityEvent], truncated: Bool)
        case fail(Int)
        case hang
        case wait(Gate)
    }

    let clock = Clock()
    private let lock = NSLock()
    private var scripts: [String: [Step]] = [:]
    private var recorded: [(key: String, since: Date)] = []
    var calls: [(key: String, since: Date)] { lock.withLock { recorded } }

    func answer(_ team: StreamTeam, _ events: [ActivityEvent], truncated: Bool = false) { push(team, .answer(events, truncated: truncated)) }
    func fail(_ team: StreamTeam, status: Int) { push(team, .fail(status)) }
    func hang(_ team: StreamTeam) { push(team, .hang) }
    func wait(_ team: StreamTeam, _ gate: Gate) { push(team, .wait(gate)) }
    private func push(_ team: StreamTeam, _ step: Step) { lock.withLock { scripts[team.key, default: []].append(step) } }

    /// Lets the main actor run until what a test waits for is so.
    @MainActor func until(_ condition: () -> Bool) async {
        for _ in 0..<12_000 where !condition() { try? await Task.sleep(for: .milliseconds(5)) }
    }

    func activity(org: String, team: String, since: Date, limit: Int?) async throws -> Activity {
        let key = "\(org)/\(team)"
        var step: Step? = lock.withLock {
            recorded.append((key, since))
            return scripts[key]?.isEmpty == false ? scripts[key]?.removeFirst() : nil
        }
        if case .wait(let gate)? = step {
            await gate.wait()
            step = lock.withLock { scripts[key]?.isEmpty == false ? scripts[key]?.removeFirst() : nil }
        }
        switch step {
        case .fail(let status)?: throw NodeError.http(status: status, message: nil)
        case .hang?:
            try await Task.sleep(for: .seconds(1_000))
            throw CancellationError()
        case .answer(let events, let truncated)?: return Activity(org: org, team: team, generatedAt: stamp(clock.now), events: events, isTruncated: truncated)
        case .wait?, nil: return Activity(org: org, team: team, generatedAt: stamp(clock.now), events: [])
        }
    }

    private func stamp(_ date: Date) -> Instant {
        try! JSONDecoder().decode(Instant.self, from: Data("\"\(ISO8601DateFormatter().string(from: date))\"".utf8))
    }
}
