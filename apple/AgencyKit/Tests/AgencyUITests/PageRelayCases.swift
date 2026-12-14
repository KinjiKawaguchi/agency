import Foundation
@testable import AgencyUI

/// What the page relay's scheme must answer, one address at a time: the two files, and a `404` for every other address. `failures` lists each address answered otherwise.
enum PageRelayCases {
    static let page = Data("<!doctype html><title>relay</title>".utf8)
    static let script = Data("console.log('relay')".utf8)

    static var files: PageRelayFiles { PageRelayFiles(contents: ["/frame/page.html": page, "/frame/page.js": script]) }

    /// An address and what it is answered: its status, and the file whose bytes come with a `200`.
    static let cases: [(url: String, status: Int, type: String?, body: Data)] = [
        ("agency-page://relay/frame/page.html", 200, "text/html", page),
        ("agency-page://relay/frame/page.js", 200, "text/javascript", script),
        ("AGENCY-PAGE://RELAY/frame/page.html", 200, "text/html", page),
    ] + notServed.map { ($0, 404, nil, Data()) }

    /// Addresses that are not the two files: another path, a query, a fragment, another host, a port, a user, an encoded or a trailing part, a case of the path, another scheme, another root.
    static let notServed = [
        "agency-page://relay/frame/x",
        "agency-page://relay/frame/page.js?q=1",
        "agency-page://relay/frame/page.html?",
        "agency-page://relay/frame/page.js#top",
        "agency-page://relay/frame/../frame/page.js",
        "agency-page://relay/%2e%2e/frame/page.js",
        "agency-page://relay/frame/%70age.js",
        "agency-page://relay/frame/page.js/",
        "agency-page://relay/frame//page.js",
        "agency-page://relay/frame/Page.js",
        "agency-page://relay/frame/",
        "agency-page://relay/frame",
        "agency-page://relay/other",
        "agency-page://relay/",
        "agency-page://relay",
        "agency-page://other/frame/page.js",
        "agency-page://relay.other/frame/page.js",
        "agency-page://%72elay/frame/page.js",
        "agency-page://%72elay/frame/page.html",
        "agency-page://relay:8080/frame/page.js",
        "agency-page://user@relay/frame/page.js",
        "agency-page://user:pass@relay/frame/page.js",
        "agency-pages://relay/frame/page.js",
        "https://relay/frame/page.js",
        "data:text/html,x",
        "about:blank",
    ]

    static func failures(files: PageRelayFiles) -> [String] {
        var failures = cases.compactMap { (url, status, type, body) -> String? in
            let answer = files.answer(for: URL(string: url))
            return answer == PageRelayFiles.Answer(status: status, contentType: type, body: body) ? nil : "\(url): \(answer.status)"
        }
        if files.answer(for: nil).status != 404 { failures.append("no address: not a 404") }
        return failures
    }
}
