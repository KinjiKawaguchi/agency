import Foundation

/// A repository on GitHub, written `owner/name`: where an issue number in a team's text leads. It holds only what GitHub allows in each part, so that what is
/// put into a link's path is never anything else.
public struct GitHubRepository: Equatable, Sendable {
    public let owner: String
    public let name: String

    public init?(_ slug: String) {
        let parts = slug.split(separator: "/", omittingEmptySubsequences: false)
        guard parts.count == 2 else { return nil }
        self.init(owner: String(parts[0]), name: String(parts[1]))
    }

    init?(owner: String, name: String) {
        guard Self.isOwner(owner), Self.isName(name) else { return nil }
        self.owner = owner
        self.name = name
    }

    /// Up to 39 letters, digits and hyphens, not starting with a hyphen.
    private static func isOwner(_ text: String) -> Bool {
        (1...39).contains(text.count) && !text.hasPrefix("-") && text.unicodeScalars.allSatisfy { $0.isASCII && ($0.properties.isAlphabetic || ("0"..."9").contains($0) || $0 == "-") }
    }

    /// Up to 100 letters, digits, `.`, `_` and `-`, and neither `.` nor `..`.
    private static func isName(_ text: String) -> Bool {
        (1...100).contains(text.count) && text != "." && text != ".."
            && text.unicodeScalars.allSatisfy { $0.isASCII && ($0.properties.isAlphabetic || ("0"..."9").contains($0) || $0 == "." || $0 == "_" || $0 == "-") }
    }

    /// The page of an issue or pull request of this repository (GitHub sends a pull request's number from `issues` to `pull`).
    func issueURL(_ number: Int) -> URL? { URL(string: "https://github.com/\(owner)/\(name)/issues/\(number)") }
}
