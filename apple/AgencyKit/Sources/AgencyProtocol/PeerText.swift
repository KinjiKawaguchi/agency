/// A sentence another node wrote about a node or a team (why a copy could not be renewed), as it is drawn until the node gives a code the app says in its own words: one line, the
/// characters that hide or reorder text shown as `?` (a line break is one too, as in every label), and at most `most` characters, as a person counts them, so a flag or an emoji of
/// several code points is not cut in the middle, then an ellipsis. A long or odd sentence of a peer cannot take the screen.
public enum PeerText {
    /// How many characters of a peer's sentence are drawn; the rest is an ellipsis.
    public static let most = 200

    public static func shown(_ text: String) -> String {
        let label = NodeLabel.shown(text)
        guard label.count > most else { return label }
        return String(label.prefix(most)).trimmingTrailingWhitespace() + "…"
    }
}

extension String {
    fileprivate func trimmingTrailingWhitespace() -> String {
        var kept = self
        while let last = kept.last, last.isWhitespace { kept.removeLast() }
        return kept
    }
}
