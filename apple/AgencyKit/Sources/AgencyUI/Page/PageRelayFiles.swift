import Foundation

/// What the page relay's scheme answers. The relay is the web's own (`web/public/frame/page.html` and `page.js`, byte for byte: `PageRelayCopyTests` holds the copy to the original), so the guard,
/// the cleaning and the sandboxed frame the page is drawn in are the ones every client ships. The answer is a pure function of the address: two files, and nothing else.
struct PageRelayFiles: Sendable {
    static let scheme = "agency-page"
    static let host = "relay"
    /// The address of the relay's document, as text: the app that loads it makes the URL, and an address that does not parse is its error to answer.
    static let pageAddress = "\(scheme)://\(host)/frame/page.html"

    struct Answer: Equatable, Sendable {
        let status: Int
        let contentType: String?
        let body: Data
    }

    /// The two paths that are answered, as they are spelled in the request (not decoded: `%2e%2e` is not a `..`), and the type each is given.
    static let types = ["/frame/page.html": "text/html", "/frame/page.js": "text/javascript"]

    private let contents: [String: Data]

    /// `contents` is the bytes of each path of `types`; a path with no bytes is answered as any other path is.
    init(contents: [String: Data]) { self.contents = contents }

    /// The two files of the app's bundle.
    static func bundled(in bundle: Bundle = .module) -> PageRelayFiles? {
        var contents: [String: Data] = [:]
        for path in types.keys {
            let name = String(path.dropFirst("/frame/".count))
            guard let url = bundle.url(forResource: name, withExtension: nil, subdirectory: "frame"), let data = try? Data(contentsOf: url) else { return nil }
            contents[path] = data
        }
        return PageRelayFiles(contents: contents)
    }

    /// `200` with the file for exactly `agency-page://relay/frame/page.html` and `…/page.js`; `404` with no body for every other address: another path, a query, a fragment, another host (an encoded spelling of the relay's included), a port,
    /// a user, an encoded or trailing part, another scheme.
    func answer(for url: URL?) -> Answer {
        guard let url, let parts = URLComponents(url: url, resolvingAgainstBaseURL: false), parts.scheme?.lowercased() == Self.scheme, parts.percentEncodedHost?.lowercased() == Self.host,
              parts.port == nil, parts.user == nil, parts.query == nil, parts.fragment == nil,
              let type = Self.types[parts.percentEncodedPath], let body = contents[parts.percentEncodedPath]
        else { return Answer(status: 404, contentType: nil, body: Data()) }
        return Answer(status: 200, contentType: type, body: body)
    }
}
