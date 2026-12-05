import Foundation

/// Text that people and agents wrote, as it is drawn: the same words, with the addresses in it made links to open outside the app. Only what `LinkTarget` allows is
/// a link. Where Markdown is read (a proposal's document), a link whose words are not its address says where it leads, right after the words.
public enum LinkedText {
    /// Plain words, shown exactly as written; the addresses in them are links. `repository` is where a bare `#123` leads; with none, only `owner/repo#123` is a link.
    public static func attributed(_ text: String, repository: GitHubRepository?) -> AttributedString {
        plain(text, repository: repository)
    }

    /// Words that were read as inline Markdown (a proposal's document): a link in them is kept only when `LinkTarget` allows it, and then says its host after its words
    /// when they are not its address; one that is not allowed is its words and the address it named, as text. The addresses written bare in the other runs are links too,
    /// except in a run that `isLiteral` names (a code span), which is left as it is.
    public static func reading(
        _ parsed: AttributedString, repository: GitHubRepository?, isLiteral: (AttributedString.Runs.Run) -> Bool = { _ in false }
    ) -> AttributedString {
        var result = AttributedString()
        for run in parsed.runs {
            let words = String(parsed[run.range].characters)
            if let target = run.link {
                result += link(words, target: target, attributes: run.attributes)
            } else if isLiteral(run) {
                result += piece(words, target: nil, attributes: run.attributes)
            } else {
                result += plain(words, repository: repository, attributes: run.attributes)
            }
        }
        return result
    }

    private static func plain(_ text: String, repository: GitHubRepository?, attributes: AttributeContainer = AttributeContainer()) -> AttributedString {
        LinkScanner.pieces(in: text, repository: repository).reduce(into: AttributedString()) { $0 += piece($1.text, target: $1.target, attributes: attributes) }
    }

    /// A Markdown link: its words, and its host after them when they are not its address. One that may not be opened is its words and the address it named, as text.
    private static func link(_ words: String, target: URL, attributes: AttributeContainer) -> AttributedString {
        guard LinkTarget.isOpenable(target) else { return piece("\(words) (\(target.absoluteString))", target: nil, attributes: attributes) }
        var result = piece(words, target: target, attributes: attributes)
        if let host = LinkTarget.disclosure(label: words, target: target) { result += piece(host, target: nil, attributes: attributes.removingLink()) }
        return result
    }

    private static func piece(_ text: String, target: URL?, attributes: AttributeContainer) -> AttributedString {
        var result = AttributedString(text)
        result.mergeAttributes(attributes)
        result.link = target
        return result
    }
}

private extension AttributeContainer {
    func removingLink() -> AttributeContainer {
        var copy = self
        copy.link = nil
        return copy
    }
}
