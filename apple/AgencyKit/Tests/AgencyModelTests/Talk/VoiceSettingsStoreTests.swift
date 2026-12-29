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
    private let away = Places(places: [.japanese: .viaServers, .english: .viaServers])

    @Test("voice input is on until the owner switches it off, and what is chosen is kept for the microphone to read")
    func onThenOff() {
        let preferences = MemorySpeechPreferences(language: .english)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.isOn && preferences.isOn(), "nothing kept is on, and english is heard on the device")
        store.turn(false)
        #expect(!store.isOn && store.isSwitchedOff && !preferences.isOn(), "switched off is kept")
        store.turn(true)
        #expect(store.isOn && preferences.isOn() && store.question == nil, "nothing is asked for a language on the device")
    }

    @Test("voice that needs the agreement is not shown on before it: the switch asks, agreeing turns voice on, and cancelling keeps nothing")
    func turningOn() {
        let preferences = MemorySpeechPreferences()
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(!store.isOn && !store.isSwitchedOff && store.summary == .off, "on by default, and not yet on")
        store.turn(true)
        #expect(store.question == .turnOn && !store.isOn && !preferences.acceptsServers())
        store.cancel()
        #expect(store.question == nil && !store.isOn && !preferences.acceptsServers() && preferences.isOn(), "cancelling changes nothing")
        store.turn(true)
        store.agree()
        #expect(store.isOn && store.question == nil && preferences.acceptsServers() && store.summary == .on(.japanese))
    }

    @Test("switched off and asked to turn on, cancelling leaves voice switched off")
    func turningOnFromOff() {
        let preferences = MemorySpeechPreferences(isOn: false)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        store.turn(true)
        #expect(store.question == .turnOn && store.isSwitchedOff)
        store.cancel()
        #expect(store.isSwitchedOff && !preferences.isOn() && !preferences.acceptsServers())
        store.turn(true)
        store.agree()
        #expect(store.isOn && !store.isSwitchedOff && preferences.isOn() && preferences.acceptsServers())
    }

    @Test("a later language can be the first that needs the agreement: it is taken only with it, and one agreement is for every language")
    func choosing() {
        let preferences = MemorySpeechPreferences(language: .english)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        store.choose(.japanese)
        #expect(store.question == .choose(.japanese) && store.language == .english && preferences.language() == .english)
        store.cancel()
        #expect(store.language == .english && preferences.language() == .english && !preferences.acceptsServers())
        store.choose(.japanese)
        store.agree()
        #expect(store.language == .japanese && preferences.language() == .japanese && store.place == .viaServers(isAgreed: true))
        let both = VoiceSettingsStore(input: away, preferences: preferences)
        both.choose(.english)
        #expect(both.question == nil && both.language == .english && both.isOn, "agreed once, for every language")
    }

    @Test("switching voice off takes the agreement back, and turning it on again asks again")
    func offTakesItBack() {
        let preferences = MemorySpeechPreferences(acceptsServers: true)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.isOn)
        store.turn(false)
        #expect(!store.isAgreed && !preferences.acceptsServers())
        store.turn(true)
        #expect(store.question == .turnOn && !store.isOn)
    }

    @Test("switched off while a question stands, the question is gone and nothing is agreed after it")
    func offWhileAsked() {
        let preferences = MemorySpeechPreferences(language: .english)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        store.choose(.japanese)
        store.turn(false)
        store.agree()
        #expect(store.question == nil && !preferences.acceptsServers() && store.isSwitchedOff && store.language == .english)
    }

    @Test("nothing is agreed where nothing is asked, and a language that cannot be recognized asks nothing")
    func agreeOnlyWhenAsked() {
        let preferences = MemorySpeechPreferences()
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        store.agree()
        #expect(!preferences.acceptsServers())
        let none = VoiceSettingsStore(input: Places(places: [:]), preferences: MemorySpeechPreferences(isOn: false))
        none.turn(true)
        #expect(none.question == nil && none.isOn && none.place == .unavailable(.languageNotSupported) && none.summary == .unavailable)
    }

    @Test("what was kept is read back: on, the language and the agreements")
    func readsBack() {
        let preferences = MemorySpeechPreferences(isOn: true, language: .english, acceptsServers: true)
        let store = VoiceSettingsStore(input: mixed, preferences: preferences)
        #expect(store.isOn && store.language == .english && store.isAgreed)
    }

    /// The device's store of the choices, in memory.
    private final class Device: SpeechValues, @unchecked Sendable {
        var held: [String: Any] = [:]
        func object(forKey key: String) -> Any? { held[key] }
        func set(_ value: Any?, forKey key: String) { held[key] = value }
        func removeObject(forKey key: String) { held[key] = nil }
    }

    @Test("an agreement kept for one language is not one for all: it is taken out and asked once more, and the new one is kept")
    func oldAgreement() {
        let device = Device()
        device.held = ["agency.voice.servers.ja-JP": true, "agency.voice.servers.en-US": true]
        let store = VoiceSettingsStore(input: away, preferences: StoredSpeechPreferences(values: device))
        #expect(!store.isAgreed && !store.isOn && device.held.isEmpty)
        store.turn(true)
        store.cancel()
        #expect(!VoiceSettingsStore(input: away, preferences: StoredSpeechPreferences(values: device)).isAgreed, "cancelling keeps nothing")
        store.turn(true)
        store.agree()
        #expect(VoiceSettingsStore(input: away, preferences: StoredSpeechPreferences(values: device)).isAgreed)
    }

    @Test("what is chosen is written on the device and read at the next launch: voice on is the choice until it is switched off")
    func writtenAndRead() {
        let device = Device()
        let first = StoredSpeechPreferences(values: device)
        #expect(first.isOn() && first.language() == nil && !first.acceptsServers())
        first.save(isOn: false)
        first.save(language: .english)
        first.save(acceptsServers: true)
        let next = StoredSpeechPreferences(values: device)
        #expect(!next.isOn() && next.language() == .english && next.acceptsServers())
        next.save(isOn: true)
        next.save(acceptsServers: false)
        #expect(next.isOn() && !next.acceptsServers())
    }
}
