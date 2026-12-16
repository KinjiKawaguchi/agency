import AgencyProtocol
import Foundation

extension Explanation {
    /// A request's main body as one whole HTML page the app draws in a frame of its own (capability `requestPages`, "Request pages" in `docs/protocol.md`), and the words that stand for it where it is
    /// not drawn. A page is held only when the node would take it (`Page::check_limits`, pinned by `testdata/request-page-limits.json`, which the node's tests read too): the app is never looser, and
    /// holds nothing the node refuses. A page it does not hold is none, and the request and the rest of the explanation stay. The html is the author's as it is written: nothing here changes a character of it.
    public struct Page: Decodable, Equatable, Sendable {
        public let html: String
        /// Holds no hidden character but a newline (see `isWithinLimits`), so it is shown as it is, and it stays a `ShownText` so that a looser rule can never put one on a screen.
        @ShownText public private(set) var fallback: String

        /// The most Unicode scalars (as the node's `chars().count()`) a page and its fallback may have: `agency_proto::page::limits::HTML` and `FALLBACK`.
        public static let maxHTML = 200_000
        public static let maxFallback = 2_000

        private enum Keys: String, CodingKey { case html, fallback }

        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Keys.self)
            let html = try container.decode(String.self, forKey: .html)
            let fallback = try container.decode(String.self, forKey: .fallback)
            guard Self.isWithinLimits(html: html, fallback: fallback) else {
                throw DecodingError.dataCorrupted(.init(codingPath: container.codingPath, debugDescription: "a request's page is empty, beyond its limits or holds a hidden character"))
            }
            self.html = html
            _fallback = ShownText(wrappedValue: fallback)
        }

        /// The node's rule, both texts: not empty or white space alone, within the count of Unicode scalars, and no hidden character (`NodeLabel.hidden(in:)`, the set of
        /// `testdata/label-hidden-chars.json`, the kept flags passed over) but a newline, a tab and a carriage return in the html, and but a newline in the fallback.
        static func isWithinLimits(html: String, fallback: String) -> Bool {
            hasText(html, atMost: maxHTML) && NodeLabel.hidden(in: html).allSatisfy { [0x09, 0x0A, 0x0D].contains($0.value) }
                && hasText(fallback, atMost: maxFallback) && NodeLabel.hidden(in: fallback).allSatisfy { $0.value == 0x0A }
        }

        private static func hasText(_ text: String, atMost limit: Int) -> Bool {
            !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && text.unicodeScalars.count <= limit
        }
    }
}
