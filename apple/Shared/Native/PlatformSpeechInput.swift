import AgencyModel
import AVFoundation
import Foundation
import Speech

/// The platform's speech recognizer behind `SpeechInput`: `SFSpeechRecognizer` fed by an `AVAudioEngine` tap. It keeps no recording and writes no audio and no
/// words anywhere (not to a file, a log or a report): the words go to the stream and nowhere else.
///
/// - Where the language is recognized on the device (`supportsOnDeviceRecognition`) the request is made `requiresOnDeviceRecognition`, and the audio does not
///   leave the device. Where it is not, the request goes to Apple's servers only when the owner said yes (`mayUseServers`); there is no silent fallback.
/// - The audio session (iPhone) is `.record` in mode `.measurement`, and is let go, with the engine, at stop, on an interruption and when recognition ends.
final class PlatformSpeechInput: SpeechInput, @unchecked Sendable {
    /// One recognizer for the app: the engine and the audio session are shared things.
    static let shared = PlatformSpeechInput()

    private let lock = NSLock()
    private var engine: AVAudioEngine?
    private var request: SFSpeechAudioBufferRecognitionRequest?
    private var task: SFSpeechRecognitionTask?
    private var continuation: AsyncStream<SpeechEvent>.Continuation?
    /// Which run this is, so that a late callback of an earlier one says nothing.
    private var generation = 0
    private var isStopping = false
    /// Listens for the system taking the audio, for the run that is on.
    private var interruption: NSObjectProtocol?

    // MARK: Permission and availability

    func permission() async -> SpeechPermission {
        let speech = await withCheckedContinuation { (answer: CheckedContinuation<SFSpeechRecognizerAuthorizationStatus, Never>) in
            SFSpeechRecognizer.requestAuthorization { answer.resume(returning: $0) }
        }
        guard speech == .authorized else { return .denied }
        #if os(iOS)
        let microphone = await AVAudioApplication.requestRecordPermission()
        #else
        let microphone = await AVCaptureDevice.requestAccess(for: .audio)
        #endif
        return microphone ? .granted : .denied
    }

    func availability(of language: SpeechLanguage) -> SpeechAvailability {
        guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: language.localeIdentifier)) else { return .unavailable(.languageNotSupported) }
        guard recognizer.isAvailable else { return .unavailable(.notAvailableNow) }
        return recognizer.supportsOnDeviceRecognition ? .onDevice : .viaServers
    }

    // MARK: Listening

    func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> {
        let (stream, continuation) = AsyncStream<SpeechEvent>.makeStream()
        stopCurrent(silently: true)
        guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: language.localeIdentifier)), recognizer.isAvailable else {
            return Self.failed(continuation, stream, .other)
        }
        let onDevice = recognizer.supportsOnDeviceRecognition
        // Off the device only with the owner's word: where it cannot be done on the device and the owner did not accept the servers, nothing is heard.
        guard onDevice || mayUseServers else { return Self.failed(continuation, stream, .other) }

        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.requiresOnDeviceRecognition = onDevice
        request.addsPunctuation = true
        let engine = AVAudioEngine()
        do {
            try Self.activateAudioSession()
            let input = engine.inputNode
            input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { buffer, _ in request.append(buffer) }
            engine.prepare()
            try engine.start()
        } catch {
            engine.inputNode.removeTap(onBus: 0)
            Self.deactivateAudioSession()
            return Self.failed(continuation, stream, .other)
        }
        let run = lock.withLock { () -> Int in
            generation += 1
            isStopping = false
            self.engine = engine
            self.request = request
            self.continuation = continuation
            return generation
        }
        let task = recognizer.recognitionTask(with: request) { [weak self] result, error in
            self?.received(result, error, run: run)
        }
        lock.withLock { if generation == run { self.task = task } }
        observeInterruptions(run: run)
        return stream
    }

    func stop() { stopCurrent(silently: false) }

    // MARK: What the recognizer says

    private func received(_ result: SFSpeechRecognitionResult?, _ error: Error?, run: Int) {
        let target = lock.withLock { () -> (AsyncStream<SpeechEvent>.Continuation, Bool)? in
            guard generation == run, let continuation else { return nil }
            return (continuation, isStopping)
        }
        guard let (continuation, wasStopped) = target else { return }
        if let result {
            continuation.yield(.words(result.bestTranscription.formattedString, isFinal: result.isFinal))
        }
        guard result?.isFinal == true || error != nil else { return }
        // A recognition that failed of itself says why; one that was stopped says nothing more than that it is over.
        if let error, !wasStopped { continuation.yield(.failed(Self.failure(of: error))) }
        finish(run: run)
    }

    /// "No speech detected" of the speech service (`kAFAssistantErrorDomain`, 1110): nothing that sounded like speech was heard.
    private static func failure(of error: Error) -> SpeechFailure {
        let issue = error as NSError
        return issue.domain == "kAFAssistantErrorDomain" && issue.code == 1110 ? .noSpeech : .other
    }

    // MARK: Letting go

    /// Stops the engine and the audio at once, and asks the recognizer to finish what it heard; the final words, if any, still come through the stream.
    private func stopCurrent(silently: Bool) {
        let (run, engine, request, task) = lock.withLock { () -> (Int, AVAudioEngine?, SFSpeechAudioBufferRecognitionRequest?, SFSpeechRecognitionTask?) in
            isStopping = true
            defer { self.engine = nil; self.request = nil }
            return (generation, self.engine, self.request, self.task)
        }
        if let engine {
            engine.stop()
            engine.inputNode.removeTap(onBus: 0)
        }
        request?.endAudio()
        Self.deactivateAudioSession()
        guard task != nil else { return }
        if silently {
            task?.cancel()
            finish(run: run)
            return
        }
        // The final words normally arrive at once; a recognizer that does not answer is cancelled so that the run always ends.
        DispatchQueue.global().asyncAfter(deadline: .now() + 3) { [weak self] in
            guard let self, self.isCurrent(run) else { return }
            self.task?.cancel()
            self.finish(run: run)
        }
    }

    private func isCurrent(_ run: Int) -> Bool { lock.withLock { generation == run && continuation != nil } }

    /// Ends the run: the last event of every run is `.ended`, and what the run held is let go.
    private func finish(run: Int) {
        let continuation = lock.withLock { () -> AsyncStream<SpeechEvent>.Continuation? in
            guard generation == run else { return nil }
            defer { self.continuation = nil; self.task = nil; self.request = nil; self.engine = nil }
            return self.continuation
        }
        guard let continuation else { return }
        stopObservingInterruptions()
        Self.deactivateAudioSession()
        continuation.yield(.ended)
        continuation.finish()
    }

    private static func failed(_ continuation: AsyncStream<SpeechEvent>.Continuation, _ stream: AsyncStream<SpeechEvent>, _ failure: SpeechFailure) -> AsyncStream<SpeechEvent> {
        continuation.yield(.failed(failure))
        continuation.yield(.ended)
        continuation.finish()
        return stream
    }

    // MARK: The audio session

    private static func activateAudioSession() throws {
        #if os(iOS)
        let session = AVAudioSession.sharedInstance()
        try session.setCategory(.record, mode: .measurement, options: .duckOthers)
        try session.setActive(true, options: .notifyOthersOnDeactivation)
        #endif
    }

    /// Lets the audio session go, so that another app's audio is not held. It is safe to ask again when it is already let go.
    private static func deactivateAudioSession() {
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
    }

    /// A call, another app taking the audio or the system does: the run ends, and says so.
    private func observeInterruptions(run: Int) {
        #if os(iOS)
        let token = NotificationCenter.default.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: nil) { [weak self] note in
            guard let self, self.isCurrent(run), note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt == AVAudioSession.InterruptionType.began.rawValue else { return }
            self.interrupt(run: run)
        }
        lock.withLock { interruption = token }
        #endif
    }

    private func stopObservingInterruptions() {
        let token = lock.withLock { () -> NSObjectProtocol? in defer { interruption = nil }; return interruption }
        if let token { NotificationCenter.default.removeObserver(token) }
    }

    private func interrupt(run: Int) {
        let continuation = lock.withLock { generation == run ? self.continuation : nil }
        continuation?.yield(.failed(.interrupted))
        stopCurrent(silently: true)
    }
}
