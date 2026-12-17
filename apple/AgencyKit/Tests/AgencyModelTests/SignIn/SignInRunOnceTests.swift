@testable import AgencyModel
import Foundation
import Testing

@Suite("SignInRunOnce")
struct SignInRunOnceTests {
    private struct Refused: Error, Equatable {}

    /// What the system's session does when it cannot be presented: its completion handler fires with an error, and `start()` answers `false` as well.
    @Test("a completion that fires and then a start that fails resume once, and the first answer is kept")
    func completionThenStartFails() async throws {
        let url = URL(string: "agency://callback")!
        let result: URL = try await withCheckedThrowingContinuation { continuation in
            let once = ResumeOnce(continuation)
            #expect(once.resume(returning: url))
            #expect(!once.resume(throwing: Refused()), "the start that failed after the completion does nothing")
        }
        #expect(result == url)
    }

    @Test("a start that fails and then a completion that fires resume once, and the first answer is kept")
    func startFailsThenCompletion() async {
        do {
            _ = try await withCheckedThrowingContinuation { (continuation: CheckedContinuation<URL, any Error>) in
                let once = ResumeOnce(continuation)
                #expect(once.resume(throwing: Refused()))
                #expect(!once.resume(returning: URL(string: "agency://late")!), "a late callback does nothing")
                #expect(!once.resume(throwing: Refused()))
            }
            Issue.record("the failure was lost")
        } catch {
            #expect(error is Refused)
        }
    }

    @Test("many callers racing for one continuation: one resumes it")
    func racing() async {
        let wins = Counter()
        _ = try? await withCheckedThrowingContinuation { (continuation: CheckedContinuation<Int, any Error>) in
            let once = ResumeOnce(continuation)
            DispatchQueue.concurrentPerform(iterations: 200) { index in
                let first = index.isMultiple(of: 2) ? once.resume(returning: index) : once.resume(throwing: Refused())
                if first { wins.add() }
            }
        }
        #expect(wins.value == 1)
    }

    @Test("two calls at once run the work once and both get its result; a call after it ended runs it again")
    @MainActor
    func oneAtATime() async {
        let flight = OneAtATime<Int>()
        let runs = Counter()
        let gate = Gate()
        let work: @MainActor @Sendable () async -> Int = {
            runs.add()
            await gate.wait()
            return runs.value
        }
        async let first = flight.run(work)
        async let second = flight.run(work)
        // Both calls are in before the work ends.
        await Task.yield()
        await Task.yield()
        gate.open()
        let (a, b) = await (first, second)
        #expect(a == 1 && b == 1)
        #expect(runs.value == 1)
        let again = await flight.run { runs.add(); return runs.value }
        #expect(again == 2, "the next sign-in runs, not the one that ended")
    }

    @Test("it waits until the window is there, and does not wait when it is")
    @MainActor
    func waitsForTheWindow() async throws {
        let asked = Counter()
        try await WaitUntil.ready(poll: .milliseconds(1)) { asked.add(); return asked.value >= 4 }
        #expect(asked.value == 4)
        let already = Counter()
        try await WaitUntil.ready(poll: .milliseconds(1)) { already.add(); return true }
        #expect(already.value == 1)
    }

    @Test("a wait with a limit ends with TimedOut once the limit has passed, and one that is met before it does not")
    @MainActor
    func timesOut() async throws {
        let asked = Counter()
        do {
            try await WaitUntil.ready(poll: .milliseconds(1), timeout: .milliseconds(20)) { asked.add(); return false }
            Issue.record("it came back without a window")
        } catch {
            #expect(error as? WaitUntil.TimedOut == WaitUntil.TimedOut())
        }
        #expect(asked.value > 1, "it asked more than once before it gave up")
        let met = Counter()
        try await WaitUntil.ready(poll: .milliseconds(1), timeout: .seconds(5)) { met.add(); return met.value >= 3 }
        #expect(met.value == 3)
    }

    @Test("a wait that is cancelled ends, and does not poll for ever")
    @MainActor
    func cancelled() async {
        let task = Task { @MainActor in try await WaitUntil.ready(poll: .milliseconds(1)) { false } }
        try? await Task.sleep(for: .milliseconds(10))
        task.cancel()
        do {
            try await task.value
            Issue.record("it came back without a window")
        } catch {
            #expect(error is CancellationError)
        }
    }
}

private final class Counter: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0
    func add() { lock.lock(); count += 1; lock.unlock() }
    var value: Int { lock.lock(); defer { lock.unlock() }; return count }
}

@MainActor
private final class Gate {
    private var isOpen = false
    private var waiting: [CheckedContinuation<Void, Never>] = []
    func wait() async {
        if isOpen { return }
        await withCheckedContinuation { waiting.append($0) }
    }
    func open() {
        isOpen = true
        waiting.forEach { $0.resume() }
        waiting = []
    }
}
