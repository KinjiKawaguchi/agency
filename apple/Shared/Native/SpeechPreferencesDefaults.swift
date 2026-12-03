import AgencyModel
import Foundation

/// What the owner chose about voice, kept in this app's defaults on this device and never sent: whether voice input is on, the language, and for each language
/// whether recognition by the platform maker's servers was accepted. No audio and no words are kept here.
struct SpeechPreferencesDefaults: SpeechPreferences {
    private static let onKey = "agency.voice.on"
    private static let languageKey = "agency.voice.language"
    private static func serversKey(_ language: SpeechLanguage) -> String { "agency.voice.servers.\(language.rawValue)" }

    /// On unless the owner switched it off: nothing kept is on.
    func isOn() -> Bool { UserDefaults.standard.object(forKey: Self.onKey) as? Bool ?? true }

    func save(isOn: Bool) { UserDefaults.standard.set(isOn, forKey: Self.onKey) }

    func language() -> SpeechLanguage? {
        UserDefaults.standard.string(forKey: Self.languageKey).flatMap(SpeechLanguage.init(rawValue:))
    }

    func save(language: SpeechLanguage) {
        UserDefaults.standard.set(language.rawValue, forKey: Self.languageKey)
    }

    func acceptsServers(for language: SpeechLanguage) -> Bool {
        UserDefaults.standard.bool(forKey: Self.serversKey(language))
    }

    func save(acceptsServers: Bool, for language: SpeechLanguage) {
        UserDefaults.standard.set(acceptsServers, forKey: Self.serversKey(language))
    }
}
