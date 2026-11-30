import Foundation
import Testing

/// Waits until `condition` holds, for up to `limit` of real time, and fails (instead of hanging for ever) when it does not.
///
/// A test waits for another task to get somewhere (a request held at a gate, a store that publishes after a hop to another executor). Counting `Task.yield()`
/// turns is not a time: a yield on the main actor returns at once when there is nothing else to run there, so a task that needs a thread of the pool to get
/// its turn on a loaded machine may not have had it by the time the count is up, and it is up in a few milliseconds or in seconds as the machine is
/// loaded. So the first turns are yields (a task on the same actor gets its turn at once), and then the wait sleeps a millisecond at a time, up to the limit.
@MainActor
func waitUntil(within limit: Duration = .seconds(30), sourceLocation: SourceLocation = #_sourceLocation, _ condition: @MainActor () -> Bool) async {
    await poll(within: limit, sourceLocation: sourceLocation) { condition() }
}

/// The same for a condition that has to be asked with `await` (a property of an actor): the same limit, the same turns and the same failure.
@MainActor
func waitUntil(within limit: Duration = .seconds(30), sourceLocation: SourceLocation = #_sourceLocation, _ condition: @MainActor () async -> Bool) async {
    await poll(within: limit, sourceLocation: sourceLocation, condition)
}

@MainActor
private func poll(within limit: Duration, sourceLocation: SourceLocation, _ condition: @MainActor () async -> Bool) async {
    let clock = ContinuousClock()
    let deadline = clock.now.advanced(by: limit)
    var turns = 0
    while await !condition(), clock.now < deadline {
        turns += 1
        if turns < 100 { await Task.yield() } else { try? await Task.sleep(for: .milliseconds(1)) }
    }
    let holds = await condition()
    #expect(holds, "waited \(limit) for a condition that never held", sourceLocation: sourceLocation)
}

@MainActor
@Suite("waitUntil")
struct WaitUntilTests {
    private final class Flag: @unchecked Sendable {
        private let lock = NSLock()
        private var value = false
        var isSet: Bool { lock.withLock { value } }
        func set() { lock.withLock { value = true } }
    }

    @Test("it returns for a condition that holds, and says nothing")
    func holds() async {
        await waitUntil { true }
    }

    @Test("it waits for real time: a condition that a thread of the pool makes true after a while is waited for")
    func waitsForTime() async {
        let flag = Flag()
        Task.detached {
            try? await Task.sleep(for: .milliseconds(600))
            flag.set()
        }
        await waitUntil { flag.isSet }
        #expect(flag.isSet)
    }

    private actor Counter {
        private(set) var value = 0
        func add() { value += 1 }
    }

    @Test("a condition that has to be awaited (a property of an actor) is waited for, as a plain one is, for real time and not for a count")
    func waitsForAnAwaitedCondition() async {
        let counter = Counter()
        Task.detached {
            try? await Task.sleep(for: .milliseconds(600))
            await counter.add()
        }
        await waitUntil { await counter.value > 0 }
        #expect(await counter.value == 1)
    }

    @Test("an awaited condition that holds is returned from, and one that never holds fails after the limit")
    func awaitedConditionLimits() async {
        let counter = Counter()
        await waitUntil { await counter.value == 0 }
        let clock = ContinuousClock()
        let took = await clock.measure {
            await withKnownIssue { await waitUntil(within: .milliseconds(150)) { await counter.value > 0 } }
        }
        // The upper bound is for a helper that hangs: how long a wait of 150 milliseconds takes is the machine's (10 seconds were seen on a loaded Mac).
        #expect(took >= .milliseconds(150) && took < .seconds(60), "it waited the limit, and no longer")
    }

    @Test("a condition that never holds fails after the limit, and does not hang")
    func fails() async {
        let clock = ContinuousClock()
        let took = await clock.measure {
            await withKnownIssue { await waitUntil(within: .milliseconds(150)) { false } }
        }
        #expect(took >= .milliseconds(150) && took < .seconds(60), "it waited the limit, and no longer")
    }
}
