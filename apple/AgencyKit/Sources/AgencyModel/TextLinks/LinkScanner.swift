import Foundation

/// A piece of text, with the page it leads to when it is a link.
struct LinkPiece: Equatable {
    let text: String
    let target: URL?
}

/// Cuts plain text into pieces: the web addresses it carries, and the issue and pull request numbers (`owner/repo#12`, and `#12` when the repository is known). The
/// text of a piece is what was written, so that a link never reads as anything but what it is.
enum LinkScanner {
    /// `nil` only if the pattern could not be compiled, which `LinkScannerTests` rules out; the text is then one piece that leads nowhere.
    static let expression: NSRegularExpression? = {
        let urlCharacters = #"[A-Za-z0-9\-._~:/?#\[\]@!$&'()*+,;=%]"#
        let pattern = #"(?<url>(?i:https?)://\#(urlCharacters)*)|(?:(?<owner>[A-Za-z0-9][A-Za-z0-9-]{0,38})/(?<repo>[A-Za-z0-9._-]{1,100}))?#(?<number>[0-9]{1,9})(?![A-Za-z0-9_])"#
        return try? NSRegularExpression(pattern: pattern)
    }()

    static func pieces(in text: String, repository: GitHubRepository?) -> [LinkPiece] {
        guard let expression else { return text.isEmpty ? [] : [LinkPiece(text: text, target: nil)] }
        var pieces: [LinkPiece] = []
        var cursor = text.startIndex
        let whole = NSRange(text.startIndex..., in: text)
        for match in expression.matches(in: text, range: whole) {
            guard let range = Range(match.range, in: text), range.lowerBound >= cursor else { continue }
            guard let piece = piece(for: match, in: text, range: range, repository: repository) else { continue }
            if cursor < piece.range.lowerBound { pieces.append(LinkPiece(text: String(text[cursor..<piece.range.lowerBound]), target: nil)) }
            pieces.append(LinkPiece(text: String(text[piece.range]), target: piece.target))
            cursor = piece.range.upperBound
        }
        if cursor < text.endIndex { pieces.append(LinkPiece(text: String(text[cursor...]), target: nil)) }
        return pieces
    }

    private static func piece(for match: NSTextCheckingResult, in text: String, range: Range<String.Index>, repository: GitHubRepository?) -> (range: Range<String.Index>, target: URL)? {
        if let url = Range(match.range(withName: "url"), in: text) { return address(in: text, range: url) }
        return reference(match, in: text, range: range, repository: repository)
    }

    /// An address stops before the punctuation that ends a sentence, and before a closing bracket that nothing in it opened. A match that is only a scheme and a host is a link
    /// only when white space, the end of the text, ASCII punctuation that ends a sentence or a closing bracket follows it.
    private static func address(in text: String, range: Range<String.Index>) -> (range: Range<String.Index>, target: URL)? {
        var end = range.upperBound
        while end > range.lowerBound, let last = text[range.lowerBound..<end].last, endsSentence(last, in: text[range.lowerBound..<end]) { end = text.index(before: end) }
        let written = String(text[range.lowerBound..<end])
        if isOnlySchemeAndHost(text[range]), !endsTheAddress(at: range.upperBound, in: text) { return nil }
        guard let url = LinkTarget.url(from: written) else { return nil }
        return (range.lowerBound..<end, url)
    }

    /// Whether what stands at `index` may follow a match that is only a scheme and a host: the end of the text, white space, ASCII punctuation that ends a sentence, or a closing
    /// bracket. What stands there is read as the character it makes with the scalars after it, and it is one scalar on the list (or a line break of two), so that a mark that
    /// combines with it, or with the host before it, does not pass.
    private static func endsTheAddress(at index: String.Index, in text: String) -> Bool {
        guard index < text.endIndex else { return true }
        var scalars = String.UnicodeScalarView()
        scalars.append(contentsOf: text.unicodeScalars[index...].prefix(2))
        guard let character = String(scalars).first else { return true }
        return character.unicodeScalars.count == 1 ? mayFollowAHost(character.unicodeScalars[character.unicodeScalars.startIndex]) : character == "\r\n"
    }

    /// The allow-list: anything else after a host makes the host the reader sees another than the one that would open.
    static func mayFollowAHost(_ scalar: Unicode.Scalar) -> Bool {
        scalar.properties.isWhitespace || Self.closers.contains(scalar)
    }

    private static let closers = Set(".,;:!?'\")]}>".unicodeScalars)

    /// Whether a match is a scheme and an authority and nothing after it: the match the scanner cut, before the punctuation of a sentence is taken off it.
    private static func isOnlySchemeAndHost(_ match: Substring) -> Bool {
        guard let scheme = match.range(of: "://") else { return false }
        let authority = LinkTarget.authority(of: String(match))
        return !authority.isEmpty && match[scheme.upperBound...].count == authority.count
    }

    private static func endsSentence(_ character: Character, in address: Substring) -> Bool {
        if ".,;:!?'".contains(character) { return true }
        if character == ")" { return address.filter { $0 == ")" }.count > address.filter { $0 == "(" }.count }
        if character == "]" { return address.filter { $0 == "]" }.count > address.filter { $0 == "[" }.count }
        return false
    }

    private static func reference(_ match: NSTextCheckingResult, in text: String, range: Range<String.Index>, repository: GitHubRepository?) -> (range: Range<String.Index>, target: URL)? {
        if range.lowerBound > text.startIndex, isBoundaryBreaker(text[text.index(before: range.lowerBound)]) { return nil }
        guard let number = Range(match.range(withName: "number"), in: text).flatMap({ Int(text[$0]) }) else { return nil }
        let named = Range(match.range(withName: "owner"), in: text).flatMap { owner in
            Range(match.range(withName: "repo"), in: text).flatMap { GitHubRepository(owner: String(text[owner]), name: String(text[$0])) }
        }
        guard let target = (named ?? repository)?.issueURL(number) else { return nil }
        return (range, target)
    }

    /// What may not stand right before a reference, or it is part of a word, a path, an address or an entity.
    private static func isBoundaryBreaker(_ character: Character) -> Bool { character.isLetter || character.isNumber || "_/#&-".contains(character) }
}
