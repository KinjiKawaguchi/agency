import Foundation

/// What the owner chose about voice, kept on the device (never sent): whether voice input is on, the language, and whether recognition by the platform maker's
/// servers was accepted, once for every language. The audio is never kept; this is only the three choices. Voice input is on until the owner switches it off, as
/// on the web.
public protocol SpeechPreferences: Sendable {
    func isOn() -> Bool
    func save(isOn: Bool)
    func language() -> SpeechLanguage?
    func save(language: SpeechLanguage)
    func acceptsServers() -> Bool
    func save(acceptsServers: Bool)
}

/// Kept in memory: for tests.
public final class MemorySpeechPreferences: SpeechPreferences, @unchecked Sendable {
    private let lock = NSLock()
    private var on: Bool
    private var chosen: SpeechLanguage?
    private var accepted: Bool

    public init(isOn: Bool = true, language: SpeechLanguage? = nil, acceptsServers: Bool = false) {
        on = isOn
        chosen = language
        accepted = acceptsServers
    }

    public func isOn() -> Bool { lock.withLock { on } }
    public func save(isOn: Bool) { lock.withLock { on = isOn } }

    public func language() -> SpeechLanguage? { lock.withLock { chosen } }
    public func save(language: SpeechLanguage) { lock.withLock { chosen = language } }
    public func acceptsServers() -> Bool { lock.withLock { accepted } }
    public func save(acceptsServers: Bool) { lock.withLock { accepted = acceptsServers } }
}
