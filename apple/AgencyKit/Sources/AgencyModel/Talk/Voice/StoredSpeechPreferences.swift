/// Where the choices about voice are written on the device: the app gives its own defaults.
public protocol SpeechValues: Sendable {
    func object(forKey key: String) -> Any?
    func set(_ value: Any?, forKey key: String)
    func removeObject(forKey key: String)
}

/// What the owner chose about voice, kept on this device and never sent: whether voice input is on, the language, and whether recognition by the platform maker's
/// servers was accepted. No audio and no words are kept here.
public struct StoredSpeechPreferences: SpeechPreferences {
    private static let onKey = "agency.voice.on"
    private static let languageKey = "agency.voice.language"
    private static let serversKey = "agency.voice.servers"

    private let values: any SpeechValues

    public init(values: any SpeechValues) {
        self.values = values
        // An agreement given for one language is not one for all of them: what was kept that way is taken out, and the owner is asked once more.
        for language in SpeechLanguage.allCases { values.removeObject(forKey: "\(Self.serversKey).\(language.rawValue)") }
    }

    /// On unless the owner switched it off: nothing kept is on.
    public func isOn() -> Bool { values.object(forKey: Self.onKey) as? Bool ?? true }

    public func save(isOn: Bool) { values.set(isOn, forKey: Self.onKey) }

    public func language() -> SpeechLanguage? {
        (values.object(forKey: Self.languageKey) as? String).flatMap(SpeechLanguage.init(rawValue:))
    }

    public func save(language: SpeechLanguage) { values.set(language.rawValue, forKey: Self.languageKey) }

    public func acceptsServers() -> Bool { values.object(forKey: Self.serversKey) as? Bool ?? false }

    public func save(acceptsServers: Bool) { values.set(acceptsServers, forKey: Self.serversKey) }
}
