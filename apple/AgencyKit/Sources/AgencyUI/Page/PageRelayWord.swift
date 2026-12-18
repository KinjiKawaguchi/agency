import Foundation

/// The bare words of the page relay that the app takes, and the only ones: the relay says more than these (`probe-done`, `pick-ended`, and the words that carry a place, a pick or a recommended
/// option as text), and every other word is refused here, so that nothing a page chose reaches the app through the relay's window. A word is taken whole: the same text with anything before or after it
/// is no word. The words that carry text are the places and the proposal's, which take them by name with tests of their own.
enum PageRelayWord: String, CaseIterable, Sendable {
    case ready = "agency-page-ready"
    case drawn = "agency-page-drawn"
    case beat = "agency-page-beat"
    case moved = "agency-page-moved"

    /// The word a message of the page's web view is, or `nil`: anything that is not exactly one of the four, whatever it is made of.
    init?(from message: Any) {
        guard let text = message as? String, let word = Self(rawValue: text) else { return nil }
        self = word
    }

    /// The four words as a JSON array, for the script that forwards them: the script and this type cannot spell them differently.
    static var json: String {
        let words = allCases.map(\.rawValue)
        guard let data = try? JSONSerialization.data(withJSONObject: words), let text = String(data: data, encoding: .utf8) else { return "[]" }
        return text
    }
}
