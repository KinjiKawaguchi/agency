@testable import AgencyModel
import Foundation
import Testing

/// A recognizer that only says where each language would be recognized: the settings never listen.
private struct Places: SpeechInput {
    var places: [SpeechLanguage: SpeechAvailability]
    func permission() async -> SpeechPermission { .granted }
    func availability(of language: SpeechLanguage) -> SpeechAvailability { places[language] ?? .unavailable(.languageNotSupported) }
    func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> { AsyncStream { $0.finish() } }
    func stop() {}
    func leave() {}
}

@Suite("VoiceSettingsStore")
@MainActor
struct VoiceSettingsStoreTests {
    private let mixed = Places(places: [.japanese: .viaServers, .english: .onDevice])

    @Test("voice input is on until the owner switches it off, and what is chosen is kept for the microphone to read")
    func onThenOff() {
        let preferences = MemorySpeechPreferences()
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.isOn && preferences.isOn(), "nothing kept is on")
        #expect(store.place == .viaServers(isAgreed: false), "japanese goes by the servers and nothing is agreed yet")
        store.choose(.english)
        #expect(store.language == .english && preferences.language() == .english)
        store.setOn(false)
        #expect(!store.isOn && !preferences.isOn(), "switched off is kept")
        store.setOn(true)
        #expect(preferences.isOn())
    }

    @Test("a language recognized by the servers needs the owner's agreement, kept per language, before the microphone may listen")
    func agreement() {
        let preferences = MemorySpeechPreferences()
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.place == .viaServers(isAgreed: false), "japanese goes by the servers: not before an agreement")
        store.agree()
        #expect(store.place == .viaServers(isAgreed: true) && preferences.acceptsServers(for: .japanese))
        store.choose(.english)
        #expect(store.place == .onDevice && !preferences.acceptsServers(for: .english), "english is on the device: nothing was asked, nothing is agreed")
    }

    @Test("taking the agreement back puts the language as it was before it was agreed, for that language only, and agreeing again restores it")
    func withdraw() {
        let preferences = MemorySpeechPreferences(isOn: true, language: .japanese, accepted: [.japanese, .english])
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.place == .viaServers(isAgreed: true))
        store.withdraw()
        #expect(store.place == .viaServers(isAgreed: false) && !preferences.acceptsServers(for: .japanese) && store.agreedLanguages == [.english], "only the language shown is taken back")
        #expect(preferences.acceptsServers(for: .english), "the other language keeps its agreement")
        let kept = MemorySpeechPreferences(isOn: true, language: .japanese)
        let never = VoiceSettingsStore(input: mixed, preferences: kept)
        never.withdraw()
        #expect(never.agreedLanguages.isEmpty && !kept.acceptsServers(for: .japanese), "nothing to take back changes nothing")
        store.agree()
        #expect(store.place == .viaServers(isAgreed: true) && preferences.acceptsServers(for: .japanese))
    }

    @Test("an agreement is only for a language the servers would recognize")
    func agreeOnlyViaServers() {
        let preferences = MemorySpeechPreferences(isOn: true, language: .english)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        store.agree()
        #expect(!preferences.acceptsServers(for: .english), "an on-device language is not agreed to the servers")
        let none = VoiceSettingsStore(input: Places(places: [:]), preferences: MemorySpeechPreferences(isOn: true))
        none.agree()
        #expect(none.place == .unavailable(.languageNotSupported) && none.agreedLanguages.isEmpty)
    }

    @Test("what was kept is read back: on, the language and the agreements")
    func readsBack() {
        let preferences = MemorySpeechPreferences(isOn: true, language: .english, accepted: [.japanese])
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.isOn && store.language == .english && store.agreedLanguages == [.japanese])
    }
}
