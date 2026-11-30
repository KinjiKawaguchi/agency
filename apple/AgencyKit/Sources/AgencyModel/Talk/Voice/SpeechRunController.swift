import Foundation

/// What a platform recognizer reports while a run is on.
public enum SpeechReport: Equatable, Sendable {
    case words(String, isFinal: Bool)
    case failed(SpeechFailure)
    /// The recognizer is finished: it has said all it will say.
    case finished
}

/// What listening holds for one run, as the platform has it: the audio (the microphone tap, the engine, the audio session) and the recognition.
public protocol SpeechPlatformRun: Sendable {
    /// Lets go of the audio at once and tells the recognizer that the audio is over, so that it finishes what it heard. Safe to call more than once.
    func stopListening()
    /// Gives up the recognition without waiting for what it would still say.
    func cancel()
}

/// The platform's recognizer, in the few things a run is made of. `apple/Shared` implements it with `SFSpeechRecognizer` and `AVAudioEngine`; the tests fake it, so
/// that what is let go, and when, is tested here and not only read in the source.
public protocol SpeechPlatform: Sendable {
    func permission() async -> SpeechPermission
    func availability(of language: SpeechLanguage) -> SpeechAvailability
    /// Starts the audio and the recognition. What was started is let go before this throws. `report` may be called from any thread, and from inside this call.
    func start(language: SpeechLanguage, onDevice: Bool, report: @escaping @Sendable (SpeechReport) -> Void) throws -> any SpeechPlatformRun
}

/// A `SpeechInput` made of a platform's recognizer: it decides where the audio is heard (on the device where the language allows, the servers only with the
/// owner's word), and sees that every run ends the same way: the audio is let go, the last event is `.ended`, and nothing of an earlier run reaches a later one.
public final class SpeechRunController: SpeechInput, @unchecked Sendable {
    private let platform: any SpeechPlatform
    private let grace: TimeInterval
    private let after: @Sendable (TimeInterval, @escaping @Sendable () -> Void) -> Void

    private let lock = NSLock()
    /// Which run is on; an event, a release or a timeout of another run says nothing.
    private var generation = 0
    private var continuation: AsyncStream<SpeechEvent>.Continuation?
    private var run: (any SpeechPlatformRun)?

    /// - Parameters:
    ///   - grace: how long a recognizer that was told to stop has to say what it heard before it is given up.
    ///   - after: runs the work after a delay (the tests run it by hand).
    public init(
        platform: any SpeechPlatform, grace: TimeInterval = 3,
        after: @escaping @Sendable (TimeInterval, @escaping @Sendable () -> Void) -> Void = { delay, work in DispatchQueue.global().asyncAfter(deadline: .now() + delay, execute: work) }
    ) {
        self.platform = platform
        self.grace = grace
        self.after = after
    }

    public func permission() async -> SpeechPermission { await platform.permission() }
    public func availability(of language: SpeechLanguage) -> SpeechAvailability { platform.availability(of: language) }

    public func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> {
        let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
        endCurrent()
        let id = lock.withLock { () -> Int in
            generation += 1
            self.continuation = continuation
            return generation
        }
        // On the device where the language allows; off it only with the owner's word, and never silently: where it cannot be heard on the device and the owner did
        // not accept the servers, nothing is heard.
        let place = platform.availability(of: language)
        guard place == .onDevice || (place == .viaServers && mayUseServers) else {
            finish(id, failing: .other)
            return stream
        }
        do {
            let started = try platform.start(language: language, onDevice: place == .onDevice) { [weak self] report in self?.received(report, run: id) }
            let isStillOn = lock.withLock { () -> Bool in
                guard generation == id, self.continuation != nil else { return false }
                run = started
                return true
            }
            // The run ended (by a report from inside `start`, or another began) before the platform handed it over: it is let go now.
            if !isStillOn { started.stopListening(); started.cancel() }
        } catch {
            finish(id, failing: .other)
        }
        return stream
    }

    /// Stops listening: the audio is let go at once and the recognizer is asked to finish what it heard, which still comes through the stream; one that does not
    /// answer within the grace is given up, so that the run always ends.
    public func stop() {
        let (id, current) = lock.withLock { (generation, run) }
        guard let current else { return }
        current.stopListening()
        after(grace) { [weak self] in
            guard let self, self.isOn(id) else { return }
            current.cancel()
            self.finish(id)
        }
    }

    /// The app is not the one the owner is using (another app, the background, the window closed, the screen locked): the run ends at once, without a word of why.
    public func leave() { endCurrent() }

    // MARK: A run

    private func isOn(_ id: Int) -> Bool { lock.withLock { generation == id && continuation != nil } }

    private func received(_ report: SpeechReport, run id: Int) {
        guard let continuation = lock.withLock({ generation == id ? self.continuation : nil }) else { return }
        switch report {
        case .words(let text, let isFinal): continuation.yield(.words(text, isFinal: isFinal))
        case .failed(let failure): finish(id, failing: failure)
        case .finished: finish(id)
        }
    }

    /// Ends the current run, if any, at once.
    private func endCurrent() {
        let (id, current) = lock.withLock { (generation, run) }
        guard isOn(id) else { return }
        current?.cancel()
        finish(id)
    }

    /// The last of every run: what it held is let go, then `.ended`, and the stream is finished. Does nothing for a run that is over or is not the current one.
    private func finish(_ id: Int, failing failure: SpeechFailure? = nil) {
        let (continuation, current) = lock.withLock { () -> (AsyncStream<SpeechEvent>.Continuation?, (any SpeechPlatformRun)?) in
            guard generation == id, let continuation = self.continuation else { return (nil, nil) }
            defer { self.continuation = nil; self.run = nil }
            return (continuation, self.run)
        }
        guard let continuation else { return }
        current?.stopListening()
        if let failure { continuation.yield(.failed(failure)) }
        continuation.yield(.ended)
        continuation.finish()
    }
}
