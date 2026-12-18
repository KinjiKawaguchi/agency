import Foundation
import Observation

/// What the settings row of voice input shows and changes: whether voice input is on, the language it listens in, and where that language would be recognized, with the
/// owner's agreement when it is by the platform maker's servers. It keeps the choices in `SpeechPreferences`, the ones the composer's microphone reads, and it never
/// listens: only the composer's microphone does, so the agreement given here is the only way the audio may leave the device.
@MainActor
@Observable
public final class VoiceSettingsStore {
    /// Where the language would be recognized, and what the owner has said about it.
    public enum Place: Equatable, Sendable {
        /// On this device: the audio does not leave it, and nothing is asked.
        case onDevice
        /// By the platform maker's servers: the owner agrees once for the language before the audio may leave the device.
        case viaServers(isAgreed: Bool)
        case unavailable(SpeechUnavailable)
    }

    public private(set) var isOn: Bool
    public private(set) var language: SpeechLanguage
    /// The languages the owner has agreed to send to the servers for, as the preferences hold them.
    public private(set) var agreedLanguages: Set<SpeechLanguage>

    @ObservationIgnored private let input: any SpeechInput
    @ObservationIgnored private let preferences: any SpeechPreferences

    public init(input: any SpeechInput, preferences: any SpeechPreferences) {
        self.input = input
        self.preferences = preferences
        isOn = preferences.isOn()
        language = preferences.language() ?? .japanese
        agreedLanguages = Set(SpeechLanguage.allCases.filter { preferences.acceptsServers(for: $0) })
    }

    public var place: Place {
        switch input.availability(of: language) {
        case .onDevice: .onDevice
        case .viaServers: .viaServers(isAgreed: agreedLanguages.contains(language))
        case .unavailable(let why): .unavailable(why)
        }
    }

    /// What the row says at its right end: off, on with the language, or that no language can be recognized here.
    public var summary: SettingsVoice {
        let isNoneRecognized = SpeechLanguage.allCases.allSatisfy { if case .unavailable = input.availability(of: $0) { true } else { false } }
        if isNoneRecognized { return .unavailable }
        return isOn ? .on(language) : .off
    }

    public func setOn(_ next: Bool) {
        guard next != isOn else { return }
        isOn = next
        preferences.save(isOn: next)
    }

    public func choose(_ next: SpeechLanguage) {
        guard next != language else { return }
        language = next
        preferences.save(language: next)
    }

    /// The owner agrees to send the audio of the language to the platform maker's servers. Only where the language is recognized by them.
    public func agree() {
        guard case .viaServers(isAgreed: false) = place else { return }
        preferences.save(acceptsServers: true, for: language)
        agreedLanguages.insert(language)
    }

    /// The owner takes back the agreement to send the audio of the language to the platform maker's servers. The language is then as it was before it was agreed: the microphone
    /// opens these settings instead of listening, until the owner agrees again, and a run that is listening ends at once. Nothing changes for a language that was not agreed.
    public func withdraw() {
        guard agreedLanguages.contains(language) else { return }
        preferences.save(acceptsServers: false, for: language)
        agreedLanguages.remove(language)
        input.leave()
    }
}
