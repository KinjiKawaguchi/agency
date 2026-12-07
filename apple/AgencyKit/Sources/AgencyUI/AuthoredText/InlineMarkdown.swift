#if canImport(SwiftUI)
import AgencyModel
import Foundation

/// A proposal's inline Markdown as it is drawn: read by the platform's parser, then taken through `LinkedText.reading`, which keeps only the links that may be opened and
/// says the host of one whose words are not its address.
enum InlineMarkdown {
    static func attributed(_ text: String) -> AttributedString {
        let parsed = (try? AttributedString(markdown: text, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace))) ?? AttributedString(text)
        return LinkedText.reading(parsed, repository: nil) { $0.inlinePresentationIntent?.contains(.code) == true }
    }
}
#endif
