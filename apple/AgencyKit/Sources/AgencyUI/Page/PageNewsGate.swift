import AgencyModel
import Foundation

/// What the adapter passes on of the relay's words about the drawn page (docs/protocol.md, "Places and the page's recommendation"): its places and the option it recommends (`PageNews`), and
/// no pick, since the app asks for none. A word about the page counts only once the relay said the page is drawn, and each of the two only once: the relay says each once, so a second is not
/// the relay's. What it is about goes on as it came, and `PageReport` reads it again as untrusted text.
struct PageNewsGate {
    private var isDrawn = false
    private var taken: Set<String> = []

    /// The two words as a JSON array, and the longest message the script forwards, for the script: the script and this type cannot spell them differently.
    static var json: String {
        let words = [PageNews.placesWord, PageNews.recommendsWord]
        guard let data = try? JSONSerialization.data(withJSONObject: words), let text = String(data: data, encoding: .utf8) else { return "[]" }
        return text
    }

    /// Hears one of the relay's bare words: after `drawn`, the words about the page count.
    mutating func hear(_ word: PageRelayWord) {
        if word == .drawn { isDrawn = true }
    }

    /// The word about the page that `message` is, when it counts now; `nil` otherwise. A word that counts is taken, and the same word again does not count.
    mutating func taking(_ message: String) -> PageNews? {
        guard isDrawn, let news = PageNews(message: message), !taken.contains(news.word) else { return nil }
        taken.insert(news.word)
        return news
    }
}
