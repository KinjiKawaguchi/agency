#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import WebKit

/// The delegate of a spike's web view. For the control it lets everything happen as a plain web view does; otherwise it answers as the app's would: a dialog at once with the refusal, a media
/// request with `.deny`, no window, no download, and no navigation after the first load (the relay's nested `about:srcdoc` is allowed once).
///
/// What was said is capped: a page that cannot reach a relay is its own parent, and its `say` is then a message to itself that its own listener says again, so that a row can say the same thing
/// without end. The first `capacity` entries are kept, each cut to `entryLimit` characters, and the length of everything that was said is counted.
@MainActor
final class PageSpikeDelegate: NSObject, WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler {
    static let capacity = 24
    static let entryLimit = 160

    private let isControl: Bool
    private(set) var says: [String] = []
    private(set) var saysLength = 0
    private(set) var isLoaded = false
    private var topLoads = 0
    private var frameLoads = 0

    init(isControl: Bool) { self.isControl = isControl }

    func note(_ text: String) {
        saysLength += text.count
        if says.count < Self.capacity || text == "ran" || text.hasPrefix("word:") { says.append(String(text.prefix(Self.entryLimit))) }
    }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) { note(String(describing: message.body)) }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { isLoaded = true }
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { isLoaded = true }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { isLoaded = true; note("load-failed") }
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { note("process-terminated") }

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        if isControl { return decisionHandler(.allow) }
        let isMain = navigationAction.targetFrame?.isMainFrame ?? false
        if isMain { topLoads += 1 } else { frameLoads += 1 }
        let isFirst = isMain ? topLoads == 1 : frameLoads == 1 && navigationAction.request.url?.absoluteString == "about:srcdoc"
        if isFirst && !navigationAction.shouldPerformDownload { decisionHandler(.allow) } else { note("navigation-cancelled"); decisionHandler(.cancel) }
    }

    func webView(_ webView: WKWebView, decidePolicyFor navigationResponse: WKNavigationResponse, decisionHandler: @escaping @MainActor (WKNavigationResponsePolicy) -> Void) {
        if isControl || navigationResponse.canShowMIMEType { decisionHandler(.allow) } else { note("response-cancelled"); decisionHandler(.cancel) }
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? { nil }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor () -> Void) {
        note("delegate:alert")
        completionHandler()
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable (Bool) -> Void) {
        note("delegate:confirm")
        completionHandler(false)
    }

    func webView(_ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (String?) -> Void) {
        note("delegate:prompt")
        completionHandler(nil)
    }

    func webView(_ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin, initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType, decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void) {
        note("delegate:media-capture")
        decisionHandler(.deny)
    }
}
#endif
