import Foundation
import Observation

/// Speaking a message into the composer. A press asks for the permission (the first time), finds where the platform would recognize the language (on the
/// device, or by its maker's servers, which the owner is asked about first), listens, and writes what it hears into the draft. **It only writes the draft:**
/// it holds no way to sign, keep or send, so what is sent is what the owner reads in the composer and sends with the same press, and the same signature, as
/// typed words. The words it writes are checked as typed ones are, because they are the draft.
@MainActor
@Observable
public final class VoiceInputStore {
    public enum State: Equatable, Sendable {
        case idle
        /// Asking the owner for the microphone and the speech recognition.
        case asking
        /// The language is recognized by the platform maker's servers: the owner is asked before the audio leaves the device.
        case askingToUseServers(SpeechLanguage)
        case listening
        /// Stopped; what was heard is being finished.
        case stopping
        /// The owner has not allowed it (or it is restricted): said in words, and typing goes on as it was.
        case denied
        /// This language cannot be recognized now; the words say why.
        case unavailable(String)
        /// Recognition ended by itself without words, or with an error; the words say what happened.
        case failed(String)
    }

    public private(set) var state: State = .idle
    /// The words heard of the phrase being spoken, shown apart from the draft until the phrase is finished. Never part of the draft, never signed: a phrase that does not
    /// finish (the run ends, fails, is left or is sent) is let go, and the draft holds only what the recognizer said was final.
    public private(set) var interim = ""
    public private(set) var language: SpeechLanguage

    @ObservationIgnored private let input: any SpeechInput
    @ObservationIgnored private let preferences: any SpeechPreferences
    @ObservationIgnored private let canListen: @MainActor () -> Bool
    @ObservationIgnored private let write: @MainActor (_ words: String, _ separator: String) -> Void
    @ObservationIgnored private var run: Task<Void, Never>?
    /// Which press this is, so that a press that was waiting (for the owner's permission) when the page was left starts nothing afterwards.
    @ObservationIgnored private var epoch = 0
    /// Which run of listening this is, so that the events of an earlier one are not read as the later one's.
    @ObservationIgnored private var runID = 0

    /// - Parameters:
    ///   - canListen: whether listening may start now (not while a message is being signed).
    ///   - write: puts finished words at the end of the draft, after `separator` when the draft does not end in a space.
    public init(
        input: any SpeechInput, preferences: any SpeechPreferences, canListen: @escaping @MainActor () -> Bool,
        write: @escaping @MainActor (_ words: String, _ separator: String) -> Void
    ) {
        self.input = input
        self.preferences = preferences
        self.canListen = canListen
        self.write = write
        language = preferences.language() ?? .japanese
    }

    public var isListening: Bool { state == .listening }

    /// Chooses the language of the voice, kept on the device. Not while listening: it would change under the words being heard.
    public func choose(_ next: SpeechLanguage) {
        guard state != .listening, state != .stopping, next != language else { return }
        language = next
        preferences.save(language: next)
        if case .askingToUseServers = state { state = .idle }
    }

    /// The button: starts listening, or stops it when it is on.
    public func press() async {
        switch state {
        case .listening:
            stop()
            return
        case .asking, .askingToUseServers, .stopping:
            return
        case .idle, .denied, .unavailable, .failed:
            break
        }
        guard canListen() else { return }
        epoch += 1
        let mine = epoch
        state = .asking
        let permission = await input.permission()
        // The page was left (or another press began) while the owner was being asked, or a message began to be signed: nothing starts afterwards.
        guard mine == epoch, state == .asking else { return }
        guard canListen() else {
            state = .idle
            return
        }
        guard permission == .granted else {
            state = .denied
            return
        }
        switch input.availability(of: language) {
        case .unavailable(let why):
            state = .unavailable(why == .languageNotSupported ? Ja.Talk.Voice.languageNotSupported : Ja.Talk.Voice.notAvailableNow)
        case .viaServers:
            if preferences.acceptsServers(for: language) { listen(mayUseServers: true) } else { state = .askingToUseServers(language) }
        case .onDevice:
            listen(mayUseServers: false)
        }
    }

    /// The owner's answer to the question about the platform maker's servers.
    public func answerServers(accepting: Bool) {
        guard case .askingToUseServers(let asked) = state, asked == language else { return }
        preferences.save(acceptsServers: accepting, for: asked)
        // The question may have been on screen while a message began to be signed: the microphone is not turned on then.
        guard accepting, canListen() else {
            state = .idle
            return
        }
        listen(mayUseServers: true)
    }

    /// Stops listening: what was heard is finished and written, then the state goes back to idle.
    public func stop() {
        guard state == .listening else { return }
        state = .stopping
        input.stop()
    }

    /// The screen is going away (another app, the background, the window closing, the screen locked): whatever is on stops at once and lets the audio go, a press that
    /// is still asking starts nothing afterwards, and the words that are not finished are let go: only a finished phrase is ever written into the draft.
    public func leave() {
        epoch += 1
        switch state {
        case .asking, .askingToUseServers:
            state = .idle
        case .listening, .stopping:
            interim = ""
            end()
        case .idle, .denied, .unavailable, .failed:
            break
        }
    }

    /// The message is being sent: stops at once and lets go of what was heard and is not written, so that the words that are signed are the ones on the
    /// screen, and none comes late into the next message.
    public func stopForSending() {
        guard state == .listening || state == .stopping else { return }
        interim = ""
        end()
    }

    /// Stops for good: the events that are still to come are not read, so none is written afterwards (the reading task is cancelled with the run).
    private func end() {
        input.stop()
        run?.cancel()
        run = nil
        state = .idle
    }

    private func listen(mayUseServers: Bool) {
        interim = ""
        state = .listening
        runID += 1
        let id = runID
        let events = input.listen(in: language, mayUseServers: mayUseServers)
        run = Task { [weak self] in
            for await event in events { self?.handle(event, run: id) }
        }
    }

    private func handle(_ event: SpeechEvent, run id: Int) {
        // What comes after the run is over (left, or sent), or from an earlier run, is not read: an old `.ended` does not stop a new run.
        guard id == runID, state == .listening || state == .stopping else { return }
        switch event {
        case .words(let heard, let isFinal):
            if isFinal {
                write(heard, language.separator)
                interim = ""
            } else {
                interim = heard
            }
        case .failed(let failure):
            interim = ""
            state = .failed(Self.words(for: failure))
            run = nil
        case .ended:
            // The words that were not finished when recognition ended are let go with it: the draft holds finished phrases only.
            interim = ""
            state = .idle
            run = nil
        }
    }

    private static func words(for failure: SpeechFailure) -> String {
        switch failure {
        case .noSpeech: Ja.Talk.Voice.noSpeech
        case .interrupted: Ja.Talk.Voice.interrupted
        case .other: Ja.Talk.Voice.failed
        }
    }
}
