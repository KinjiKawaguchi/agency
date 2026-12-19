import Foundation
import Observation

/// Speaking a message into the composer. A press listens, and writes what it hears into the draft: when voice is off, or the language is recognized by the platform
/// maker's servers and the owner has not agreed to that, it opens the voice row of the settings instead, where both are chosen (`VoiceSettingsStore`), and asks for nothing.
/// Otherwise it asks for the permission (the first time), listens where the platform recognizes the language, and writes what it hears. **It only writes the draft:**
/// it holds no way to sign, keep or send, so what is sent is what the owner reads in the composer and sends with the same press, and the same signature, as
/// typed words. The words it writes are checked as typed ones are, because they are the draft.
@MainActor
@Observable
public final class VoiceInputStore {
    public enum State: Equatable, Sendable {
        case idle
        /// Asking the owner for the microphone and the speech recognition.
        case asking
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
    /// What the voice row of the settings holds: whether voice is on, the language, and the agreement to the servers. The same object as the row's, so a change made there is the
    /// next press's, in a conversation that is already open.
    public let settings: VoiceSettingsStore

    @ObservationIgnored private let input: any SpeechInput
    @ObservationIgnored private let canListen: @MainActor () -> Bool
    @ObservationIgnored private let write: @MainActor (_ words: String, _ separator: String) -> Void
    @ObservationIgnored private let openSettings: @MainActor () -> Void
    @ObservationIgnored private var run: Task<Void, Never>?
    /// Which press this is, so that a press that was waiting (for the owner's permission) when the page was left starts nothing afterwards.
    @ObservationIgnored private var epoch = 0
    /// Which run of listening this is, so that the events of an earlier one are not read as the later one's.
    @ObservationIgnored private var runID = 0
    /// The language of the run that is on: the words it hears are joined as that language is written, whatever the settings say meanwhile.
    @ObservationIgnored private var spokenLanguage = SpeechLanguage.japanese

    /// - Parameters:
    ///   - canListen: whether listening may start now (not while a message is being signed).
    ///   - write: puts finished words at the end of the draft, after `separator` when the draft does not end in a space.
    ///   - openSettings: shows the voice row of the settings, for a press that voice cannot answer until the owner has chosen there.
    public init(
        input: any SpeechInput, settings: VoiceSettingsStore, canListen: @escaping @MainActor () -> Bool,
        write: @escaping @MainActor (_ words: String, _ separator: String) -> Void, openSettings: @escaping @MainActor () -> Void = {}
    ) {
        self.input = input
        self.settings = settings
        self.canListen = canListen
        self.write = write
        self.openSettings = openSettings
    }

    public var isListening: Bool { state == .listening }

    /// The microphone's name: what a press does now. Only voice being off changes it from "start" (the press shows the settings where voice is switched on, as on the web);
    /// a language that still waits for the agreement keeps it, and the press shows the same row.
    public var micWord: String {
        if isListening { return Ja.Talk.Voice.stop }
        return settings.isOn ? Ja.Talk.Voice.start : Ja.Talk.Voice.off
    }

    /// The button: starts listening, or stops it when it is on. When voice is off, or the language goes by the platform maker's servers and the owner has not agreed to that,
    /// it opens the voice row of the settings and asks for nothing: nothing about voice is chosen under the field.
    public func press() async {
        switch state {
        case .listening:
            stop()
            return
        case .asking, .stopping:
            return
        case .idle, .denied, .unavailable, .failed:
            break
        }
        guard settings.isOn else {
            openSettings()
            return
        }
        guard canListen() else { return }
        let spoken = settings.language
        let place = settings.place
        switch place {
        case .unavailable(let why):
            state = .unavailable(why == .languageNotSupported ? Ja.Talk.Voice.languageNotSupported : Ja.Talk.Voice.notAvailableNow)
            return
        case .viaServers(isAgreed: false):
            openSettings()
            return
        case .viaServers(isAgreed: true), .onDevice:
            break
        }
        epoch += 1
        let mine = epoch
        state = .asking
        let permission = await input.permission()
        // The page was left (or another press began) while the owner was being asked, or a message began to be signed: nothing starts afterwards.
        guard mine == epoch, state == .asking else { return }
        // What the owner chose while the question was open is read again: voice off, or the agreement for the language taken back, starts nothing.
        guard canListen(), settings.isOn, settings.place == place else {
            state = .idle
            return
        }
        guard permission == .granted else {
            state = .denied
            return
        }
        listen(in: spoken, mayUseServers: place != .onDevice)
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
        case .asking:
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

    private func listen(in spoken: SpeechLanguage, mayUseServers: Bool) {
        interim = ""
        state = .listening
        spokenLanguage = spoken
        runID += 1
        let id = runID
        let events = input.listen(in: spoken, mayUseServers: mayUseServers)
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
                write(heard, spokenLanguage.separator)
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
