import Foundation

/// What the owner chose about voice, kept on the device (never sent): the language, and for each language whether recognition by the platform maker's
/// servers was accepted. The audio is never kept; this is only the two choices.
public protocol SpeechPreferences: Sendable {
    func language() -> SpeechLanguage?
    func save(language: SpeechLanguage)
    func acceptsServers(for language: SpeechLanguage) -> Bool
    func save(acceptsServers: Bool, for language: SpeechLanguage)
}

/// Kept in memory: for tests.
public final class MemorySpeechPreferences: SpeechPreferences, @unchecked Sendable {
    private let lock = NSLock()
    private var chosen: SpeechLanguage?
    private var accepted: Set<SpeechLanguage> = []

    public init(language: SpeechLanguage? = nil, accepted: Set<SpeechLanguage> = []) {
        chosen = language
        self.accepted = accepted
    }

    public func language() -> SpeechLanguage? { lock.withLock { chosen } }
    public func save(language: SpeechLanguage) { lock.withLock { chosen = language } }
    public func acceptsServers(for language: SpeechLanguage) -> Bool { lock.withLock { accepted.contains(language) } }
    public func save(acceptsServers: Bool, for language: SpeechLanguage) {
        lock.withLock { if acceptsServers { accepted.insert(language) } else { accepted.remove(language) } }
    }
}
