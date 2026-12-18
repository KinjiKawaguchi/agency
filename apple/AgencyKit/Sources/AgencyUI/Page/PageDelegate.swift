#if canImport(WebKit)
import Foundation
import WebKit

/// What the app answers when a page's web view asks (agency#4111): every answer is a refusal, given at once, and what happens is told to `onEvent` as a word and never as what the page said. The
/// page's own dialogs, windows, camera and microphone, device motion (iOS), downloads and navigations are all refused here, as the content blocker refuses their requests; a refusal that depends on one
/// layer alone is not trusted. A file picker is refused on macOS; on iOS WebKit has no public hook for it, so its own picker shows, and a file chosen there stays in the page, because the content blocker
/// refuses every load that is not the relay's.
@MainActor
final class PageDelegate: NSObject, WKNavigationDelegate, WKUIDelegate {
    enum Event: Equatable, Sendable {
        case navigationRefused
        case loadFailed
        case processEnded
    }

    private let onEvent: (Event) -> Void
    private(set) var navigation = PageNavigation()

    init(onEvent: @escaping (Event) -> Void) { self.onEvent = onEvent }

    // MARK: Navigation

    func webView(
        _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
    ) {
        // A navigation with no target frame asks for a new window: it is refused, and uses up neither load.
        guard let frame = navigationAction.targetFrame else {
            onEvent(.navigationRefused)
            decisionHandler(.cancel)
            return
        }
        let decision = navigation.deciding(address: navigationAction.request.url?.absoluteString, isMainFrame: frame.isMainFrame)
        navigation = decision.next
        guard decision.isAllowed else {
            onEvent(.navigationRefused)
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.allow)
    }

    /// A response is shown or the navigation is cancelled; never saved as a download.
    func webView(
        _ webView: WKWebView, decidePolicyFor navigationResponse: WKNavigationResponse, decisionHandler: @escaping @MainActor (WKNavigationResponsePolicy) -> Void
    ) {
        decisionHandler(navigationResponse.canShowMIMEType ? .allow : .cancel)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation?, withError error: Error) { onEvent(.loadFailed) }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation?, withError error: Error) { onEvent(.loadFailed) }
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { onEvent(.processEnded) }

    // MARK: Windows, dialogs, devices

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? { nil }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor () -> Void) {
        completionHandler()
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (Bool) -> Void) {
        completionHandler(false)
    }

    func webView(
        _ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (String?) -> Void
    ) {
        completionHandler(nil)
    }

    func webView(
        _ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin, initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType,
        decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void
    ) {
        decisionHandler(.deny)
    }

    #if os(iOS)
    func webView(_ webView: WKWebView, requestDeviceOrientationAndMotionPermissionFor origin: WKSecurityOrigin, initiatedByFrame frame: WKFrameInfo, decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void) { decisionHandler(.deny) }
    #endif

    #if os(macOS)
    func webView(_ webView: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor ([URL]?) -> Void) {
        completionHandler(nil)
    }
    #endif
}
#endif
