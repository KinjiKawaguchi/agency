import Foundation

/// What the owner chose about voice, kept on the device (never sent): whether voice input is on, the language, and for each language whether recognition by the
/// platform maker's servers was accepted. The audio is never kept; this is only the three choices. Voice input is on until the owner switches it off, as on the web.
public protocol SpeechPreferences: Sendable {
    func isOn() -> Bool
    func save(isOn: Bool)
    func language() -> SpeechLanguage?
    func save(language: SpeechLanguage)
    func acceptsServers(for language: SpeechLanguage) -> Bool
    func save(acceptsServers: Bool, for language: SpeechLanguage)
}

/// Kept in memory: for tests.
public final class MemorySpeechPreferences: SpeechPreferences, @unchecked Sendable {
    private let lock = NSLock()
    private var on: Bool
    private var chosen: SpeechLanguage?
    private var accepted: Set<SpeechLanguage> = []

    public init(isOn: Bool = true, language: SpeechLanguage? = nil, accepted: Set<SpeechLanguage> = []) {
        on = isOn
        chosen = language
        self.accepted = accepted
    }

    public func isOn() -> Bool { lock.withLock { on } }
    public func save(isOn: Bool) { lock.withLock { on = isOn } }

    public func language() -> SpeechLanguage? { lock.withLock { chosen } }
    public func save(language: SpeechLanguage) { lock.withLock { chosen = language } }
    public func acceptsServers(for language: SpeechLanguage) -> Bool { lock.withLock { accepted.contains(language) } }
    public func save(acceptsServers: Bool, for language: SpeechLanguage) {
        lock.withLock { if acceptsServers { accepted.insert(language) } else { accepted.remove(language) } }
    }
}
