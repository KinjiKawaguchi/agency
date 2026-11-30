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
    let clock = ContinuousClock()
    let deadline = clock.now.advanced(by: limit)
    var turns = 0
    while !condition(), clock.now < deadline {
        turns += 1
        if turns < 100 { await Task.yield() } else { try? await Task.sleep(for: .milliseconds(1)) }
    }
    #expect(condition(), "waited \(limit) for a condition that never held", sourceLocation: sourceLocation)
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

    @Test("it returns at once for a condition that holds, without sleeping")
    func holds() async {
        let clock = ContinuousClock()
        let took = await clock.measure { await waitUntil { true } }
        #expect(took < .milliseconds(500))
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

    @Test("a condition that never holds fails after the limit, and does not hang")
    func fails() async {
        let clock = ContinuousClock()
        let took = await clock.measure {
            await withKnownIssue { await waitUntil(within: .milliseconds(150)) { false } }
        }
        #expect(took >= .milliseconds(150) && took < .seconds(20), "it waited the limit, and no longer")
    }
}
