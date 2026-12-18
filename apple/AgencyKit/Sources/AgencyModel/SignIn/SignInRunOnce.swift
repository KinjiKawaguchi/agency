import Foundation

/// Resumes a continuation exactly once, whichever of the callers comes first. A second `resume` of a checked continuation is a fatal error, and the system's
/// web authentication session can call its completion handler with an error and also answer `false` from `start()` for the same failure: the two paths
/// share this guard, and the one that comes second does nothing.
public final class ResumeOnce<Value: Sendable>: @unchecked Sendable {
    private let lock = NSLock()
    private var continuation: CheckedContinuation<Value, any Error>?

    public init(_ continuation: CheckedContinuation<Value, any Error>) {
        self.continuation = continuation
    }

    /// Resumes with the value, unless the continuation was resumed already. Says whether this call was the one that resumed it.
    @discardableResult
    public func resume(returning value: Value) -> Bool {
        guard let taken = take() else { return false }
        taken.resume(returning: value)
        return true
    }

    /// Resumes with the error, unless the continuation was resumed already. Says whether this call was the one that resumed it.
    @discardableResult
    public func resume(throwing error: any Error) -> Bool {
        guard let taken = take() else { return false }
        taken.resume(throwing: error)
        return true
    }

    private func take() -> CheckedContinuation<Value, any Error>? {
        lock.lock()
        defer { lock.unlock() }
        let taken = continuation
        continuation = nil
        return taken
    }
}

/// Runs a piece of work for one caller at a time: a call that comes while the work runs waits for it and gets its result, and does not start it again.
/// Two sign-ins at once would open two sheets over one window.
@MainActor
public final class OneAtATime<Value: Sendable> {
    private var running: Task<Value, Never>?

    public init() {}

    public func run(_ work: @escaping @MainActor @Sendable () async -> Value) async -> Value {
        if let running { return await running.value }
        let task = Task { @MainActor in await work() }
        running = task
        let value = await task.value
        running = nil
        return value
    }
}

/// Waits for what a sign-in needs before it starts: a window to open over. A web authentication session started with no window to present in is refused, so the
/// sign-in that is asked for at launch (before the first window is on screen) waits for one, and starts when it is.
public enum WaitUntil {
    /// The wait ran out before the condition held.
    public struct TimedOut: Error, Equatable {}

    /// Waits until `isReady` holds, and for no longer than `timeout` when one is given: a sign-in that waits for a window that never comes would hold every later tap behind it
    /// (`OneAtATime`) and say nothing.
    @MainActor
    public static func ready(poll: Duration = .milliseconds(250), timeout: Duration? = nil, _ isReady: @MainActor () -> Bool) async throws {
        var waited = Duration.zero
        while !isReady() {
            if let timeout, waited >= timeout { throw TimedOut() }
            try await Task.sleep(for: poll)
            waited += poll
        }
    }
}
