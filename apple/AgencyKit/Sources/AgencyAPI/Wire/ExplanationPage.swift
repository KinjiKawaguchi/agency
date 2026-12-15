import AgencyProtocol
import Foundation

extension Explanation {
    /// A request's main body as one whole HTML page the app draws in a frame of its own (capability `requestPages`, "Request pages" in `docs/protocol.md`), and the words that stand for it where it is
    /// not drawn. The page is the author's as it is written: nothing here changes a character of `html`. A page that is empty, or beyond the limits, is no page, and the request stays with what it says.
    public struct Page: Decodable, Equatable, Sendable {
        public let html: String
        @ShownText public private(set) var fallback: String

        /// The most characters (Unicode scalars, as the node counts them) a page and its fallback may have: `agency_proto::page::limits`.
        public static let maxHTML = 200_000
        public static let maxFallback = 2_000

        private enum Keys: String, CodingKey { case html, fallback }

        public init(from decoder: any Decoder) throws {
            let container = try decoder.container(keyedBy: Keys.self)
            let html = try container.decode(String.self, forKey: .html)
            let fallback = try container.decode(ShownText.self, forKey: .fallback)
            guard Self.isWithinLimits(html: html, fallback: fallback.wrappedValue) else {
                throw DecodingError.dataCorrupted(.init(codingPath: container.codingPath, debugDescription: "a request's page is empty or beyond its limits"))
            }
            self.html = html
            _fallback = fallback
        }

        static func isWithinLimits(html: String, fallback: String) -> Bool {
            !html.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && html.unicodeScalars.count <= maxHTML
                && !fallback.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && fallback.unicodeScalars.count <= maxFallback
        }
    }
}
