import Foundation

/// What the adapter passes on of the relay's words about the drawn page (docs/protocol.md, "Places and the page's recommendation"): its places and the option it recommends, and no pick, since
/// the app asks for none. A word about the page counts only once the relay said the page is drawn, and each of the two only once: the relay says each once, so a second is not the relay's. The
/// message goes on as it came, and the app reads it again as untrusted text (`PageNews(message:)` and `PageReport` in AgencyModel). The page folder builds on its own, so the two words are spelled
/// here as well, and a test holds them to `PageNews`.
struct PageNewsGate {
    /// The two words, each followed by what it is about.
    static let words = ["agency-page-places ", "agency-page-recommends "]
    /// The longest message of one of these words that is passed on, the word itself included.
    static let mostCharacters = 80_000

    private var isDrawn = false
    private var taken: Set<String> = []

    /// The two words as a JSON array, for the script: the script and this type cannot spell them differently.
    static var json: String {
        guard let data = try? JSONSerialization.data(withJSONObject: words), let text = String(data: data, encoding: .utf8) else { return "[]" }
        return text
    }

    /// The word `message` starts with, read by scalars, or `nil` when it starts with neither.
    static func word(of message: String) -> String? {
        words.first { message.unicodeScalars.starts(with: $0.unicodeScalars) }
    }

    /// Hears one of the relay's bare words: after `drawn`, the words about the page count.
    mutating func hear(_ word: PageRelayWord) {
        if word == .drawn { isDrawn = true }
    }

    /// `message` when it is a word about the page that counts now, within `mostCharacters`; `nil` otherwise. A word that counts is taken, and the same word again does not count.
    mutating func taking(_ message: String) -> String? {
        guard isDrawn, message.utf16.count <= Self.mostCharacters, let word = Self.word(of: message), !taken.contains(word) else { return nil }
        taken.insert(word)
        return message
    }
}
