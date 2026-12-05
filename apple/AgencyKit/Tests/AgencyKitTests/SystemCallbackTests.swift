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
        func add(_ thing: String) { lock.withLock { things.append(thing) } }
        var all: [String] { lock.withLock { things } }
    }

    /// The thread the main actor runs on, which is the process's main thread where the system's main queue is served by it.
    private static func mainActorThread() async -> ObjectIdentifier { await MainActor.run { ObjectIdentifier(Thread.current) } }

    private static func place(of thread: ObjectIdentifier, mainIs main: ObjectIdentifier) -> String { thread == main ? "main" : "other" }

    @Test("a handler without a thing runs its work on the main thread, whichever thread called it")
    func toMainRunsOnMain() async {
        let seen = Seen()
        let main = await Self.mainActorThread()
        let handler = SystemCallback.toMain { seen.add(Self.place(of: ObjectIdentifier(Thread.current), mainIs: main)) }
        await fromAnotherThread { handler() }
        for _ in 0..<200 where seen.all.isEmpty { try? await Task.sleep(for: .milliseconds(10)) }
        #expect(seen.all == ["main"])
    }

    @Test("a handler with a thing hands it over, even a thing that is not Sendable, and the work runs on the main thread")
    func toMainWithAThing() async {
        final class Thing { let name = "task" }
        let seen = Seen()
        let main = await Self.mainActorThread()
        let handler: @Sendable (Thing) -> Void = SystemCallback.toMain { (thing: Thing) in seen.add("\(thing.name) \(Self.place(of: ObjectIdentifier(Thread.current), mainIs: main))") }
        await fromAnotherThread { handler(Thing()) }
        for _ in 0..<200 where seen.all.isEmpty { try? await Task.sleep(for: .milliseconds(10)) }
        #expect(seen.all == ["task main"])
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
        await fromAnotherThread { answers.add("other: \(SystemCallback.onMain { MainActor.assertIsolated(); return 41 + 1 })") }
        let fromMain = await MainActor.run { SystemCallback.onMain { MainActor.assertIsolated(); return 41 + 1 } }
        answers.add("main: \(fromMain)")
        #expect(answers.all == ["other: 42", "main: 42"])
    }

    @Test("an observer is told on the main thread of a notification posted from another one, once for each post, and not after it is removed")
    func observeTellsMain() async {
        let center = NotificationCenter()
        let name = Notification.Name("system-callback-test")
        let seen = Seen()
        let main = await Self.mainActorThread()
        let tokens = SystemCallback.observe([name], in: center) { _ in seen.add(Self.place(of: ObjectIdentifier(Thread.current), mainIs: main)) }
        #expect(tokens.count == 1)
        await fromAnotherThread { center.post(name: name, object: nil) }
        await fromAnotherThread { center.post(name: name, object: nil) }
        for _ in 0..<200 where seen.all.count < 2 { try? await Task.sleep(for: .milliseconds(10)) }
        #expect(seen.all == ["main", "main"])
        for token in tokens { center.removeObserver(token) }
        await fromAnotherThread { center.post(name: name, object: nil) }
        try? await Task.sleep(for: .milliseconds(100))
        #expect(seen.all.count == 2)
    }

    @Test("an observer of several names is told of each of them")
    func observeSeveralNames() async {
        let center = NotificationCenter()
        let names = [Notification.Name("a-system-callback"), Notification.Name("b-system-callback")]
        let seen = Seen()
        let tokens = SystemCallback.observe(names, in: center) { note in seen.add(note.name.rawValue) }
        #expect(tokens.count == 2)
        for name in names { center.post(name: name, object: nil) }
        for _ in 0..<200 where seen.all.count < 2 { try? await Task.sleep(for: .milliseconds(10)) }
        #expect(Set(seen.all) == Set(names.map(\.rawValue)))
        for token in tokens { center.removeObserver(token) }
    }
}
