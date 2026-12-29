import Foundation

/// The one place a callback of the system enters the app's code that lives on the main actor.
///
/// The system calls back on a thread of its own: the queue of a background task, a notification's posting thread, the handler of an expiring task, the pool thread of a delegate
/// method that is `async`. A closure written inside a main-actor type is itself main-actor isolated, and Swift 6 checks that at its entry: handed to the system as it is, the
/// first call from another thread ends the app (agency#2227, a tap on a notification). So a callback of the system is never a closure of ours that touches the app's state: it
/// is what this makes, a closure that belongs to no actor and either moves the work to the main actor or does work that needs none. `SystemCallbackGuardTests` fails for a
/// registration with the system that does not go through here.
public enum SystemCallback {
    /// Runs `work` on the main actor, whatever thread this is called from, and returns the task that ends with it. The primitive the others are made of.
    @discardableResult
    public static func hop(_ work: @escaping @MainActor () -> Void) -> Task<Void, Never> {
        Task { @MainActor in work() }
    }

    /// A handler for a system call that takes none: it can be called on any thread, and `work` runs on the main actor.
    public static func toMain(_ work: @escaping @MainActor @Sendable () -> Void) -> @Sendable () -> Void {
        { hop(work) }
    }

    /// A handler for a system call that gives one thing (a background task, a notification). The thing is the system's own object: it is handed to the main actor whole, and the
    /// thread the system called from does not use it after.
    public static func toMain<Input>(_ work: @escaping @MainActor @Sendable (Input) -> Void) -> @Sendable (Input) -> Void {
        { input in
            let handoff = Handoff(value: input)
            hop { work(handoff.value) }
        }
    }

    /// A handler for a system call that gives two things, for work that needs no actor (the end of a web authentication session): `work` runs there and then, on the thread
    /// the system called from, so that of two reports of one end the first stays first. Being `@Sendable`, the closure belongs to no actor wherever it is written, and the
    /// compiler refuses one that reads an actor's state.
    public static func anywhere<First, Second>(_ work: @escaping @Sendable (First, Second) -> Void) -> @Sendable (First, Second) -> Void {
        work
    }

    /// Asks the system to tell `work` on the main actor each time one of `names` is posted on `center`, on whatever thread it is posted. The returned tokens are the observers.
    @discardableResult
    public static func observe(
        _ names: [Notification.Name], in center: NotificationCenter = .default, perform work: @escaping @MainActor @Sendable (Notification) -> Void
    ) -> [NSObjectProtocol] {
        let entry = toMain(work)
        return names.map { center.addObserver(forName: $0, object: nil, queue: nil, using: entry) }
    }

    /// A value the system asks for at once, in a call that is documented to come on the main thread (the window to present over): made on the main actor, from the main thread
    /// itself, or, when the system does not come from it, by waiting for the main queue, so that a call from elsewhere is answered and does not end the app.
    public static func onMain<Value>(_ work: @MainActor () -> Value) -> Value {
        if isOnMainQueue { return MainActor.assumeIsolated { Handoff(value: work()) }.value }
        return DispatchQueue.main.sync { MainActor.assumeIsolated { Handoff(value: work()) }.value }
    }

    /// Whether this is the main queue, the one `sync` must not wait for from itself.
    private static var isOnMainQueue: Bool {
        _ = markedMainQueue
        return Thread.isMainThread || DispatchQueue.getSpecific(key: mainQueueKey) == true
    }

    private static let mainQueueKey = DispatchSpecificKey<Bool>()
    private static let markedMainQueue: Void = DispatchQueue.main.setSpecific(key: mainQueueKey, value: true)

    private struct Handoff<Value>: @unchecked Sendable {
        let value: Value
    }
}
