#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// A text with the words searched for marked. The match ignores case, width and accents, as the search does.
enum InboxHighlight {
    static func text(_ text: String, words: String) -> AttributedString {
        var result = AttributedString(text)
        guard !words.isEmpty else { return result }
        var from = text.startIndex
        while from < text.endIndex, let found = text.range(of: words, options: [.caseInsensitive, .diacriticInsensitive, .widthInsensitive], range: from..<text.endIndex) {
            if let low = AttributedString.Index(found.lowerBound, within: result), let high = AttributedString.Index(found.upperBound, within: result) {
                result[low..<high].backgroundColor = Theme.warning.opacity(0.35)
            }
            from = found.upperBound
        }
        return result
    }
}
#endif
