#if canImport(WebKit)
import Foundation
import WebKit

/// The handler of the relay's scheme: it answers `PageRelayFiles`, as a response of its own with the status and the length, and finishes each task once. It reads nothing else and keeps nothing; a
/// request it does not know is a `404`, which a page drawn under the content blocker never reaches either.
///
/// Nothing in the app reads the status or a header of this response back from a navigation delegate: WebKit hands a delegate a plain `NSURLResponse` for a scheme that is not http or https, so a
/// cast to `HTTPURLResponse` is always `nil`. A load is confirmed by `didFinish`, and the handler's answers are proved by calling it (`PageRelaySchemeTests`).
@MainActor
final class PageRelayScheme: NSObject, WKURLSchemeHandler {
    private let files: PageRelayFiles

    init(files: PageRelayFiles) { self.files = files }

    func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
        let url = task.request.url
        let answer = files.answer(for: url)
        var headers = ["Content-Length": String(answer.body.count)]
        if let type = answer.contentType { headers["Content-Type"] = "\(type); charset=utf-8" }
        let response = HTTPURLResponse(url: url ?? URL(fileURLWithPath: "/"), statusCode: answer.status, httpVersion: "HTTP/1.1", headerFields: headers)
        guard let response else { return task.didFailWithError(URLError(.badServerResponse)) }
        task.didReceive(response)
        task.didReceive(answer.body)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}
}
#endif
