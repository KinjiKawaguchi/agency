import AgencyModel
import AVFoundation
import Foundation
import Speech
#if os(iOS)
import UIKit
#else
import AppKit
#endif

/// The app's voice input: the platform's recognizer (`PlatformSpeech`) under `SpeechRunController`, which decides where the audio is heard and sees that every run
/// ends the same way. One for the app: the engine and the audio session are shared things. It also ends its own run when the app is not the one the owner is using,
/// whatever the screen does: on a Mac the app stays running with its window closed, and a screen that sleeps or locks does not change a scene's phase.
enum PlatformSpeechInput {
    static let shared: SpeechRunController = {
        let controller = SpeechRunController(platform: PlatformSpeech())
        PlatformSpeech.leaveWhenAway { controller.leave() }
        return controller
    }()
}

/// `SFSpeechRecognizer` fed by an `AVAudioEngine` tap. It keeps no recording and writes no audio and no words anywhere (not to a file, a log or a report): the words
/// go to `report` and nowhere else. The iPhone's audio session is `.record` in mode `.measurement`, and is let go, with the engine, when the run is.
final class PlatformSpeech: SpeechPlatform {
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

    // MARK: A run

    func start(language: SpeechLanguage, onDevice: Bool, report: @escaping @Sendable (SpeechReport) -> Void) throws -> any SpeechPlatformRun {
        guard let recognizer = SFSpeechRecognizer(locale: Locale(identifier: language.localeIdentifier)) else { throw SpeechStartError.notRecognized }
        let request = SFSpeechAudioBufferRecognitionRequest()
        request.shouldReportPartialResults = true
        request.requiresOnDeviceRecognition = onDevice
        request.addsPunctuation = true
        let run = PlatformRun(request: request, report: report)
        try run.startAudio()
        run.task = recognizer.recognitionTask(with: request) { [weak run] result, error in run?.received(result, error) }
        return run
    }

    /// Calls `action` when the app is not the one the owner is using: another app, the background, a window closed, a screen asleep or locked, another account.
    static func leaveWhenAway(_ action: @escaping @Sendable () -> Void) {
        let center = NotificationCenter.default
        #if os(iOS)
        for name in [UIApplication.willResignActiveNotification, UIApplication.didEnterBackgroundNotification] {
            center.addObserver(forName: name, object: nil, queue: nil) { _ in action() }
        }
        #else
        for name in [NSApplication.didResignActiveNotification, NSWindow.willCloseNotification] {
            center.addObserver(forName: name, object: nil, queue: nil) { _ in action() }
        }
        for name in [NSWorkspace.screensDidSleepNotification, NSWorkspace.sessionDidResignActiveNotification] {
            NSWorkspace.shared.notificationCenter.addObserver(forName: name, object: nil, queue: nil) { _ in action() }
        }
        // Locking the screen with the display still on (Control-Command-Q, a hot corner) fires none of the four above: the system posts this one, a name that is not
        // documented, so a Mac that stops posting it is the thing to look for.
        DistributedNotificationCenter.default().addObserver(forName: screenLocked, object: nil, queue: nil) { _ in action() }
        #endif
    }

    #if os(macOS)
    private static let screenLocked = Notification.Name("com.apple.screenIsLocked")
    #endif
}

enum SpeechStartError: Error { case notRecognized }

/// One run: the engine and its tap, the audio session, and the recognition.
private final class PlatformRun: SpeechPlatformRun, @unchecked Sendable {
    private let request: SFSpeechAudioBufferRecognitionRequest
    private let report: @Sendable (SpeechReport) -> Void
    private let engine = AVAudioEngine()
    private let lock = NSLock()
    private var isStopped = false
    private var interruption: NSObjectProtocol?
    var task: SFSpeechRecognitionTask? {
        get { lock.withLock { _task } }
        set { lock.withLock { _task = newValue } }
    }
    private var _task: SFSpeechRecognitionTask?

    init(request: SFSpeechAudioBufferRecognitionRequest, report: @escaping @Sendable (SpeechReport) -> Void) {
        self.request = request
        self.report = report
    }

    /// Starts the microphone. What was started is let go before this throws.
    func startAudio() throws {
        do {
            try Self.activateAudioSession()
            let input = engine.inputNode
            let request = request
            input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { buffer, _ in request.append(buffer) }
            engine.prepare()
            try engine.start()
            observeInterruptions()
        } catch {
            stopListening()
            throw error
        }
    }

    func stopListening() {
        let first = lock.withLock { () -> Bool in
            defer { isStopped = true }
            return !isStopped
        }
        guard first else { return }
        engine.stop()
        engine.inputNode.removeTap(onBus: 0)
        request.endAudio()
        Self.deactivateAudioSession()
        if let token = lock.withLock({ () -> NSObjectProtocol? in defer { interruption = nil }; return interruption }) { NotificationCenter.default.removeObserver(token) }
    }

    func cancel() { task?.cancel() }

    // MARK: What the recognizer says

    func received(_ result: SFSpeechRecognitionResult?, _ error: Error?) {
        if let result { report(.words(result.bestTranscription.formattedString, isFinal: result.isFinal)) }
        if let error {
            report(.failed(Self.failure(of: error)))
        } else if result?.isFinal == true {
            report(.finished)
        }
    }

    /// "No speech detected" of the speech service (`kAFAssistantErrorDomain`, 1110): nothing that sounded like speech was heard.
    private static func failure(of error: Error) -> SpeechFailure {
        let issue = error as NSError
        return issue.domain == "kAFAssistantErrorDomain" && issue.code == 1110 ? .noSpeech : .other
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

    /// A call, another app taking the audio or the system does: the run says so, and ends.
    private func observeInterruptions() {
        #if os(iOS)
        let token = NotificationCenter.default.addObserver(forName: AVAudioSession.interruptionNotification, object: nil, queue: nil) { [weak self] note in
            guard note.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt == AVAudioSession.InterruptionType.began.rawValue else { return }
            self?.report(.failed(.interrupted))
        }
        lock.withLock { interruption = token }
        #endif
    }
}
