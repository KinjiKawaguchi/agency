#if canImport(SwiftUI) && canImport(WebKit)
import AgencyModel
import Foundation
import WebKit

/// One pass of the take-out, run by the platform's own parser: a web view that is never shown, with a blank page of the app's own in it, is given the author's page as a string
/// argument of a script the app runs in a world of its own (`callAsyncJavaScript`), which parses it with `DOMParser` (that runs nothing and fetches nothing), removes what
/// `MockSandbox` lists from the document, puts the policy and the prefetch `meta` first in its `head`, and writes the document out. The page is never loaded as a page here and
/// never found in by searching its text.
@MainActor
final class MockTakeOutRunner {
    let view: WKWebView
    private var isReady = false

    init(rules: WKContentRuleList) {
        view = WKWebView(frame: .zero, configuration: MockWebViews.configuration(rules: rules))
    }

    /// The script of a pass. The lists are given as JSON, so that nothing of them is spelled twice.
    static let script: String = {
        func json(_ values: [String]) -> String { String(decoding: (try? JSONEncoder().encode(values)) ?? Data("[]".utf8), as: UTF8.self) }
        return """
        const removedElements = new Set(\(json(MockSandbox.removedElements)));
        const removedAttributes = new Set(\(json(MockSandbox.removedAttributes)));
        function clean(root) {
          for (const element of Array.from(root.querySelectorAll('*'))) {
            const name = element.localName.toLowerCase();
            if (removedElements.has(name) || (name === 'meta' && element.hasAttribute('http-equiv'))) { element.remove(); continue; }
            for (const attribute of Array.from(element.attributes)) {
              const attributeName = attribute.name.toLowerCase();
              if (removedAttributes.has(attributeName) || attributeName.endsWith(':href')) element.removeAttribute(attribute.name);
            }
            // The content of a template is not in the document, and is taken through too.
            if (name === 'template' && element.content) clean(element.content);
          }
        }
        const document = new DOMParser().parseFromString(page, 'text/html');
        clean(document);
        function meta(httpEquiv, content) {
          const element = document.createElement('meta');
          element.setAttribute('http-equiv', httpEquiv);
          element.setAttribute('content', content);
          return element;
        }
        document.head.prepend(meta('Content-Security-Policy', policy), meta('x-dns-prefetch-control', 'off'));
        return '<!DOCTYPE html>' + document.documentElement.outerHTML;
        """
    }()

    /// One pass over a page: the page written out, taken through. Throws when the view could not be made ready or the script failed. A view whose web process ended (the system
    /// ends it in the background or under memory pressure) shows no page, and then no script gives a result: the blank page is loaded again, once, and the pass is made again.
    func pass(_ page: String) async throws -> String {
        do {
            return try await run(page)
        } catch {
            try Task.checkCancellation()
            isReady = false
            return try await run(page)
        }
    }

    private func run(_ page: String) async throws -> String {
        try await prepare()
        let result = try await view.callAsyncJavaScript(
            Self.script, arguments: ["page": page, "policy": MockSandbox.policy], in: nil, contentWorld: .defaultClient
        )
        guard let text = result as? String else { throw RunError.notText }
        return text
    }

    private enum RunError: Error { case notText, blank }

    /// The blank page of the app's own is loaded once, with no base URL; only then can a script run in it.
    private func prepare() async throws {
        guard !isReady else { return }
        let loaded = BlankLoad()
        view.navigationDelegate = loaded
        view.loadHTMLString("<!DOCTYPE html><html><head></head><body></body></html>", baseURL: nil)
        try await loaded.finished()
        isReady = true
    }

    private final class BlankLoad: NSObject, WKNavigationDelegate {
        private var continuation: CheckedContinuation<Void, Error>?
        private var result: Result<Void, Error>?

        func finished() async throws {
            try await withCheckedThrowingContinuation { (next: CheckedContinuation<Void, Error>) in
                if let result { next.resume(with: result) } else { continuation = next }
            }
        }

        private func finish(_ outcome: Result<Void, Error>) {
            guard result == nil else { return }
            result = outcome
            continuation?.resume(with: outcome)
            continuation = nil
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation?) { finish(.success(())) }
        func webView(_ webView: WKWebView, didFail navigation: WKNavigation?, withError error: Error) { finish(.failure(error)) }
        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation?, withError error: Error) { finish(.failure(error)) }

        /// The blank page is the one load; nothing else is allowed here either.
        func webView(
            _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
        ) {
            decisionHandler(result == nil ? .allow : .cancel)
        }
    }
}
#endif
