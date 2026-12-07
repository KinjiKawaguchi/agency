import Foundation
import Testing

/// How many times `waitUntil` asks before it gives up. A question is a turn of the wait (a yield, then a millisecond's sleep), so on a quiet machine this is half a minute (a sleep of a
/// millisecond takes about two) and far above what any state a test waits for needs (a few turns), and on a loaded one the same number of questions takes as much longer as the
/// machine is slower.
let waitUntilQuestions = 15_000

/// How long one wait may take at the most, on the wall clock. It is not the limit of a wait: it is for a condition that does not answer (a question that is never returned from), which
/// no count of questions can end, and it is far above what a loaded machine makes of a wait that goes on.
let waitUntilBackstop = Duration.seconds(300)

/// Waits until `condition` holds, for up to `questions` asks, and fails (instead of hanging for ever) when it does not.
///
/// A test waits for another task to get somewhere (a request held at a gate, a store that publishes after a hop to another executor). The limit is a number of questions and not a
/// time: a machine that gives the test process no time for half a minute (other builds are running on it) has made no question late, and a deadline on the wall clock would have
/// passed over a state that is about to come. Counting `Task.yield()` turns alone is not a time either: a yield on the main actor returns at once when there is nothing else to run
/// there, so a task that needs a thread of the pool to get its turn may not have had it by the time the count is up. So the first turns are yields (a task on the same actor gets
/// its turn at once), and then the wait sleeps a millisecond at a time. A question that is not answered within `backstop` of wall time fails the wait, at the line of the test.
@MainActor
func waitUntil(
    asking questions: Int = waitUntilQuestions, backstop: Duration = waitUntilBackstop, sourceLocation: SourceLocation = #_sourceLocation, _ condition: @MainActor @escaping () -> Bool
) async {
    await poll(asking: questions, backstop: backstop, sourceLocation: sourceLocation) { condition() }
}

/// The same for a condition that has to be asked with `await` (a property of an actor): the same limit, the same turns and the same failure.
@MainActor
func waitUntil(
    asking questions: Int = waitUntilQuestions, backstop: Duration = waitUntilBackstop, sourceLocation: SourceLocation = #_sourceLocation, _ condition: @MainActor @escaping () async -> Bool
) async {
    await poll(asking: questions, backstop: backstop, sourceLocation: sourceLocation, condition)
}

/// What the wait ended with: the questions it asked and whether the condition held at the last of them, or that a question was never answered.
private enum Outcome: Sendable {
    case asked(Int, holds: Bool)
    case stalled
}

/// Lets the first of two tasks say how the wait ended, and the other not.
private final class FirstToSay: @unchecked Sendable {
    private let lock = NSLock()
    private var isSaid = false
    func take() -> Bool { lock.withLock { defer { isSaid = true }; return !isSaid } }
}

@MainActor
private func ask(upTo questions: Int, _ condition: @MainActor () async -> Bool) async -> Outcome {
    var asked = 0
    while asked < questions, !Task.isCancelled, await !condition() {
        asked += 1
        if asked < 100 { await Task.yield() } else { try? await Task.sleep(for: .milliseconds(1)) }
    }
    return .asked(asked, holds: await condition())
}

@MainActor
private func poll(asking questions: Int, backstop: Duration, sourceLocation: SourceLocation, _ condition: @MainActor @escaping () async -> Bool) async {
    let outcome = await withCheckedContinuation { (continuation: CheckedContinuation<Outcome, Never>) in
        let first = FirstToSay()
        let asking = Task { @MainActor in
            let outcome = await ask(upTo: questions, condition)
            if first.take() { continuation.resume(returning: outcome) }
        }
        Task.detached {
            try? await Task.sleep(for: backstop)
            if first.take() {
                asking.cancel()
                continuation.resume(returning: .stalled)
            }
        }
    }
    switch outcome {
    case .asked(_, holds: true): break
    case .asked(let asked, holds: false): Issue.record("asked \(asked) times for a condition that never held", sourceLocation: sourceLocation)
    case .stalled: Issue.record("a question of the wait was not answered within \(backstop)", sourceLocation: sourceLocation)
    }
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

    @Test("an awaited condition that holds is returned from, and one that never holds fails after the questions of its limit, however long they take")
    func awaitedConditionLimits() async {
        let counter = Counter()
        await waitUntil { await counter.value == 0 }
        let questions = Counter()
        await withKnownIssue {
            await waitUntil(asking: 150) {
                await questions.add()
                return await counter.value > 0
            }
        }
        #expect(await questions.value == 151, "the 150 questions of the limit, and one at the end")
    }

    @Test("a condition that never holds fails after the questions of its limit, and does not hang")
    func fails() async {
        var asked = 0
        await withKnownIssue {
            await waitUntil(asking: 150) {
                asked += 1
                return false
            }
        }
        #expect(asked == 151, "the 150 questions of the limit, and one at the end")
    }

    @Test("a limit of no question asks once, and a condition that holds then is not a failure")
    func noQuestions() async {
        var asked = 0
        await waitUntil(asking: 0) {
            asked += 1
            return true
        }
        #expect(asked == 1)
    }

    @Test("a question that is never answered fails the wait at its backstop, and does not hang")
    func stalls() async {
        let clock = ContinuousClock()
        let took = await clock.measure {
            await withKnownIssue {
                await waitUntil(backstop: .milliseconds(200)) {
                    try? await Task.sleep(for: .seconds(3600))
                    return false
                }
            }
        }
        #expect(took >= .milliseconds(200), "it waited for its backstop")
    }
}
