import AgencyAPI
import AgencyProtocol
import Foundation

/// What tells one page of a request from another: its content, so that a page that is replaced by a different one (the runtime wrote the explanation again) is another page, and a page
/// that is read again unchanged is the same one. A screen keys the block that draws a page by it, so that a host made for the old page is let go and a new one is made for the new.
///
/// The key holds the SHA-256 of the page's two texts, not the texts: a page is up to 200,000 characters, and a key that is hashed and compared on every pass of a screen is 32 bytes
/// whatever the size of the page. Each text goes in behind its length, so that the end of one and the start of the next cannot be moved.
public struct PageKey: Hashable, Sendable {
    private let digest: Data

    public init(_ page: Explanation.Page) {
        digest = Sha256.digest(Self.framed([page.html, page.fallback]))
    }

    private static func framed(_ texts: [String]) -> Data {
        var data = Data()
        for text in texts {
            let bytes = Data(text.utf8)
            withUnsafeBytes(of: UInt64(truncatingIfNeeded: bytes.count).bigEndian) { data.append(contentsOf: $0) }
            data.append(bytes)
        }
        return data
    }
}
