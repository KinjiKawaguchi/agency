import Foundation
import Observation

/// What the settings row of voice input shows and changes: whether voice input is on, the language it listens in, and where that language would be recognized. It
/// keeps the choices in `SpeechPreferences`, the ones the composer's microphone reads, and it never listens.
///
/// Audio that leaves the device needs the owner's agreement, one for every language. It is asked for as it is first needed: as voice is switched on, or as a
/// language is chosen that the servers recognize, here (`question`), and at a microphone by `VoiceInputStore`. Switching voice off takes the agreement back.
@MainActor
@Observable
public final class VoiceSettingsStore {
    /// Where the language would be recognized, and whether the owner has agreed to that.
    public enum Place: Equatable, Sendable {
        /// On this device: the audio does not leave it, and nothing is asked.
        case onDevice
        /// By the platform maker's servers: the owner agrees before the audio may leave the device.
        case viaServers(isAgreed: Bool)
        case unavailable(SpeechUnavailable)
    }

    /// A choice that waits for the owner's agreement: what agreeing would go on to do.
    public enum Question: Equatable, Sendable {
        case turnOn
        case choose(SpeechLanguage)
    }

    public private(set) var language: SpeechLanguage
    /// The owner has agreed that audio may go to the platform maker's servers.
    public private(set) var isAgreed: Bool
    public private(set) var question: Question?
    /// What the owner last chose for voice. Voice is not on by this alone: see `isOn`.
    private var isChosenOn: Bool

    @ObservationIgnored private let input: any SpeechInput
    @ObservationIgnored private let preferences: any SpeechPreferences

    public init(input: any SpeechInput, preferences: any SpeechPreferences) {
        self.input = input
        self.preferences = preferences
        isChosenOn = preferences.isOn()
        language = preferences.language() ?? .japanese
        isAgreed = preferences.acceptsServers()
    }

    public var place: Place {
        switch input.availability(of: language) {
        case .onDevice: .onDevice
        case .viaServers: .viaServers(isAgreed: isAgreed)
        case .unavailable(let why): .unavailable(why)
        }
    }

    /// The owner switched voice off. A microphone then shows the settings, where a press of the switch turns it on again.
    public var isSwitchedOff: Bool { !isChosenOn }

    /// What the switch shows: voice is not switched off, and the language can be heard without an agreement that is still to be given.
    public var isOn: Bool { isChosenOn && place != .viaServers(isAgreed: false) }

    /// What the row says at its right end: off, on with the language, or that no language can be recognized here.
    public var summary: SettingsVoice {
        let isNoneRecognized = SpeechLanguage.allCases.allSatisfy { if case .unavailable = input.availability(of: $0) { true } else { false } }
        if isNoneRecognized { return .unavailable }
        return isOn ? .on(language) : .off
    }

    /// The switch. Turning voice on asks first where the language goes to the servers and nothing is agreed: voice stays off until the owner agrees.
    public func turn(_ next: Bool) {
        guard next else {
            switchOff()
            return
        }
        guard !isOn else { return }
        guard !needsAgreement(language) else {
            question = .turnOn
            return
        }
        switchOn()
    }

    /// The language. One that goes to the servers, chosen while voice is on with nothing agreed, is taken only with the agreement.
    public func choose(_ next: SpeechLanguage) {
        guard next != language else { return }
        guard !(isOn && needsAgreement(next)) else {
            question = .choose(next)
            return
        }
        take(next)
    }

    /// The owner agrees to what `question` asks, and what waited for it is done. Nothing is agreed where nothing is asked.
    public func agree() {
        guard let asked = question else { return }
        question = nil
        recordAgreement()
        switch asked {
        case .turnOn: switchOn()
        case .choose(let next): take(next)
        }
    }

    /// The owner does not agree: everything stays as it was.
    public func cancel() { question = nil }

    /// Records the agreement. Only an answer to a question calls it: the one asked here, or the one a microphone asks.
    func recordAgreement() {
        preferences.save(acceptsServers: true)
        isAgreed = true
    }

    private func needsAgreement(_ spoken: SpeechLanguage) -> Bool { !isAgreed && input.availability(of: spoken) == .viaServers }

    private func switchOn() {
        isChosenOn = true
        preferences.save(isOn: true)
    }

    /// Off takes the agreement back and ends what is listening; a question that stands is dropped, so that nothing is agreed after voice was switched off.
    private func switchOff() {
        question = nil
        isChosenOn = false
        preferences.save(isOn: false)
        isAgreed = false
        preferences.save(acceptsServers: false)
        input.leave()
    }

    private func take(_ next: SpeechLanguage) {
        language = next
        preferences.save(language: next)
    }
}
