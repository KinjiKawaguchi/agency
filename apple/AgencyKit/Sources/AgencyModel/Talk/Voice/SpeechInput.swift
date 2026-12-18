import Foundation

/// A language the owner may speak in, as the recognizer is asked for it. What the apps' words are written in is another matter: this is the voice.
public enum SpeechLanguage: String, CaseIterable, Sendable {
    case japanese = "ja-JP"
    case english = "en-US"

    /// The locale the platform's recognizer is made for.
    public var localeIdentifier: String { rawValue }

    /// The language's own name, for the choice.
    public var name: String {
        switch self {
        case .japanese: Ja.Talk.Voice.japanese
        case .english: Ja.Talk.Voice.english
        }
    }

    /// What joins words spoken after words already written: Japanese is written with no space between phrases.
    var separator: String { self == .japanese ? "" : " " }
}

/// Whether the owner has let the app use the microphone and the speech recognition: both are needed, and either refused is a refusal.
public enum SpeechPermission: Equatable, Sendable {
    case granted
    /// Refused by the owner, or restricted on the device (a profile, parental controls): the settings are where it changes, and typing goes on.
    case denied
}

/// Where the platform would turn a language's speech into words.
public enum SpeechAvailability: Equatable, Sendable {
    /// On this device: the audio does not leave it.
    case onDevice
    /// By the platform maker's servers: the audio leaves the device, so the owner is asked first.
    case viaServers
    case unavailable(SpeechUnavailable)
}

public enum SpeechUnavailable: Equatable, Sendable {
    /// The platform has no recognizer for the language.
    case languageNotSupported
    /// It has one that cannot be used now (it is busy, or it cannot reach what it needs).
    case notAvailableNow
}

/// Why recognition ended other than by being stopped.
public enum SpeechFailure: Equatable, Sendable {
    /// Nothing that sounded like speech was heard.
    case noSpeech
    /// Another app took the audio, or the system did.
    case interrupted
    case other
}

/// What recognition says while it runs.
public enum SpeechEvent: Equatable, Sendable {
    /// The words heard so far in the phrase being spoken (`isFinal` false: they may change) or the words of a phrase that is finished.
    case words(String, isFinal: Bool)
    /// Recognition stopped by itself with this reason; no more events follow.
    case failed(SpeechFailure)
    /// Recognition is over, stopped or finished: the last event of every run.
    case ended
}

/// Speech turned into text by the platform's recognizer, which `apple/Shared` implements and the tests fake. Voice is input only: it makes words and nothing
/// else; the words go to the composer, where the owner reads them, and what is sent is sent from the composer as typed words are.
public protocol SpeechInput: Sendable {
    /// The owner's permission for the microphone and the speech recognition; asked for now if it has not been asked yet.
    func permission() async -> SpeechPermission

    /// Where `language` would be recognized.
    func availability(of language: SpeechLanguage) -> SpeechAvailability

    /// Starts listening and reports what it hears. A recognition that would leave the device runs only when `mayUseServers` is true; where the language
    /// can be recognized on the device it is, whatever `mayUseServers` says. The stream ends with `.ended`.
    func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent>

    /// Stops listening: what is heard so far is finished and reported, the stream ends, and the microphone and the audio session are let go. Does
    /// nothing when nothing is listening.
    func stop()

    /// The run ends at once, without a word of why, and what was not finished is let go: the app is not the one in use, or the owner took back the agreement the run went on.
    /// Nothing when nothing is listening.
    func leave()
}
