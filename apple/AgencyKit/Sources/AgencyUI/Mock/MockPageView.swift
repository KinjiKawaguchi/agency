#if canImport(SwiftUI) && canImport(WebKit)
import AgencyModel
import SwiftUI
import WebKit

/// The page a mock's take-out gave, in a web view of its own (`MockWebViews.pageView`): loaded once with `loadHTMLString` and no base URL, and every navigation after that first
/// load is cancelled, and says so (`onEvent(.navigationAttempt)`), so that the frame falls back to the words. The page scrolls inside the view and may be zoomed.
@MainActor
struct MockPageView {
    let page: String
    let rules: WKContentRuleList
    let onEvent: (MockFrameState.Event) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(onEvent: onEvent) }

    @MainActor
    func makeWebView(_ coordinator: Coordinator) -> WKWebView {
        let view = MockWebViews.pageView(rules: rules)
        view.navigationDelegate = coordinator
        view.uiDelegate = coordinator
        view.loadHTMLString(page, baseURL: nil)
        return view
    }

    @MainActor
    final class Coordinator: NSObject, WKNavigationDelegate, WKUIDelegate {
        private let onEvent: (MockFrameState.Event) -> Void
        private var hasLoaded = false

        init(onEvent: @escaping (MockFrameState.Event) -> Void) { self.onEvent = onEvent }

        /// The first navigation is the page's own load; every other (a link, a refresh, a form, a script's, a frame's) is cancelled.
        func webView(
            _ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void
        ) {
            if hasLoaded {
                decisionHandler(.cancel)
                onEvent(.navigationAttempt)
            } else {
                hasLoaded = true
                decisionHandler(.allow)
            }
        }

        func webView(_ webView: WKWebView, didFail navigation: WKNavigation?, withError error: Error) { onEvent(.loadFailed) }
        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation?, withError error: Error) { onEvent(.loadFailed) }
        func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { onEvent(.loadFailed) }

        /// Nothing opens a window.
        func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? { nil }
    }
}

#if os(iOS)
extension MockPageView: UIViewRepresentable {
    func makeUIView(context: Context) -> WKWebView { makeWebView(context.coordinator) }
    func updateUIView(_ view: WKWebView, context: Context) {}
}
#else
extension MockPageView: NSViewRepresentable {
    func makeNSView(context: Context) -> WKWebView { makeWebView(context.coordinator) }
    func updateNSView(_ view: WKWebView, context: Context) {}
}
#endif
#endif
