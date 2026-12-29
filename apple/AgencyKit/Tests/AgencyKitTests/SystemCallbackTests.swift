import AgencyKit
import Foundation
import Testing

/// What the system's callbacks become: work on the main actor, whatever thread they were called from.
@Suite("SystemCallback")
struct SystemCallbackTests {
    /// Calls `body` from a thread that is not the main one, as a system API does.
    private func fromAnotherThread(_ body: @escaping @Sendable () -> Void) async {
        await withCheckedContinuation { (done: CheckedContinuation<Void, Never>) in
            DispatchQueue.global().async {
                #expect(!Thread.isMainThread)
                body()
                done.resume()
            }
        }
    }

    private final class Seen: @unchecked Sendable {
        private let lock = NSLock()
        private var things: [String] = []
        private var waiters: [(count: Int, resume: @Sendable () -> Void)] = []

        func add(_ thing: String) {
            let due = lock.withLock { () -> [@Sendable () -> Void] in
                things.append(thing)
                let ready = waiters.filter { things.count >= $0.count }.map(\.resume)
                waiters.removeAll { things.count >= $0.count }
                return ready
            }
            for resume in due { resume() }
        }

        var all: [String] { lock.withLock { things } }

        /// Resumes a continuation once, whichever of the thing and the limit comes first.
        private final class Once: @unchecked Sendable {
            private let lock = NSLock()
            private var continuation: CheckedContinuation<Void, Never>?
            init(_ continuation: CheckedContinuation<Void, Never>) { self.continuation = continuation }
            func resume() { lock.withLock { let taken = continuation; continuation = nil; return taken }?.resume() }
        }

        /// Waits until `count` things were seen, and gives up only after `limit`. The main queue is served by a thread that other tests running at the same time can
        /// hold for seconds, so the wait ends when the thing comes: a run that passes costs no more than a short one. The tests drain the main actor first, so that this is the
        /// net under them and a time is not what they rely on.
        func wait(forCount count: Int, limit: Duration = .seconds(30)) async {
            await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
                let once = Once(continuation)
                let isReached = lock.withLock { () -> Bool in
                    if things.count >= count { return true }
                    waiters.append((count, { once.resume() }))
                    return false
                }
                if isReached { once.resume(); return }
                Task { try? await Task.sleep(for: limit); once.resume() }
            }
        }
    }

    /// Notes `thing` for work that runs on the main actor, and traps anywhere else, in an optimized build too. The actor is asked, not the thread: on Linux nothing holds
    /// the main actor to one thread.
    private static func noteOnMainActor(_ thing: String, in seen: Seen) {
        MainActor.preconditionIsolated()
        seen.add(thing)
    }

    /// Lets the main actor run what is queued on it: a job asked for after the work was queued runs after it, because the main actor takes them in turn. This is the way to
    /// know the work was run, in place of a wait for a time.
    private static func drainMainActor() async { await MainActor.run {} }

    @Test("a handler without a thing runs its work on the main actor, whichever thread called it")
    func toMainRunsOnMain() async {
        let seen = Seen()
        let handler = SystemCallback.toMain { Self.noteOnMainActor("run", in: seen) }
        await fromAnotherThread { handler() }
        await Self.drainMainActor()
        await seen.wait(forCount: 1)
        #expect(seen.all == ["run"])
    }

    @Test("a handler with a thing hands it over, even a thing that is not Sendable, and the work runs on the main actor")
    func toMainWithAThing() async {
        final class Thing { let name = "task" }
        let seen = Seen()
        let handler: @Sendable (Thing) -> Void = SystemCallback.toMain { (thing: Thing) in Self.noteOnMainActor(thing.name, in: seen) }
        await fromAnotherThread { handler(Thing()) }
        await Self.drainMainActor()
        await seen.wait(forCount: 1)
        #expect(seen.all == ["task"])
    }

    @Test("a handler that needs no actor runs there and then on the thread that called it, though main-actor code wrote it")
    @MainActor
    func anywhereRunsWhereItIsCalled() async {
        let seen = Seen()
        // Written in main-actor code, as the sign-in writes its own: a closure of the main actor would end the process at the call below.
        let handler: @Sendable (String?, (any Error)?) -> Void = SystemCallback.anywhere { thing, _ in
            seen.add("\(thing ?? "nothing") on main: \(Thread.isMainThread)")
        }
        await fromAnotherThread { handler("url", nil) }
        #expect(seen.all == ["url on main: false"], "the work was done by the time the call returned")
    }

    @Test("hop returns the task that ends with the work, so that what follows it can wait")
    func hopEnds() async {
        let seen = Seen()
        let task = SystemCallback.hop { seen.add("first"); seen.add("second") }
        await task.value
        #expect(seen.all == ["first", "second"])
    }

    @Test("a value asked for at once is answered, from the main actor itself without waiting for the queue it is on, and from another thread by the main queue")
    func onMainAnswers() async {
        let answers = Seen()
        await fromAnotherThread { answers.add("other: \(SystemCallback.onMain { MainActor.preconditionIsolated(); return 41 + 1 })") }
        let fromMain = await MainActor.run { SystemCallback.onMain { MainActor.preconditionIsolated(); return 41 + 1 } }
        answers.add("main: \(fromMain)")
        #expect(answers.all == ["other: 42", "main: 42"])
    }

    @Test("an observer is told on the main actor of a notification posted from another thread, once for each post, and not after it is removed")
    func observeTellsMain() async {
        let center = NotificationCenter()
        let name = Notification.Name("system-callback-test")
        let seen = Seen()
        let tokens = SystemCallback.observe([name], in: center) { _ in Self.noteOnMainActor("told", in: seen) }
        #expect(tokens.count == 1)
        await fromAnotherThread { center.post(name: name, object: nil) }
        await fromAnotherThread { center.post(name: name, object: nil) }
        await Self.drainMainActor()
        await seen.wait(forCount: 2)
        #expect(seen.all == ["told", "told"])
        for token in tokens { center.removeObserver(token) }
        await fromAnotherThread { center.post(name: name, object: nil) }
        await Self.drainMainActor()
        #expect(seen.all.count == 2, "a removed observer is not told: the post was handed to the main actor, which has drained")
    }

    @Test("an observer of several names is told of each of them")
    func observeSeveralNames() async {
        let center = NotificationCenter()
        let names = [Notification.Name("a-system-callback"), Notification.Name("b-system-callback")]
        let seen = Seen()
        let tokens = SystemCallback.observe(names, in: center) { note in seen.add(note.name.rawValue) }
        #expect(tokens.count == 2)
        for name in names { center.post(name: name, object: nil) }
        await seen.wait(forCount: 2)
        #expect(Set(seen.all) == Set(names.map(\.rawValue)))
        for token in tokens { center.removeObserver(token) }
    }
}
