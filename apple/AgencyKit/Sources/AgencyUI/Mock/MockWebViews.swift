#if canImport(SwiftUI) && canImport(WebKit)
import AgencyModel
import Foundation
import WebKit

/// The two web views a mock's page goes through, both made here and nowhere else (`docs/protocol.md`, "Mocks", "On Apple platforms"): the one that takes the page apart, never
/// shown, and the one that draws what the first gave. Neither keeps anything (a non-persistent data store), neither runs a script of a page (`allowsContentJavaScript` is
/// false; the take-out is the app's own script, run in a world of its own and given the page as a string), neither fetches anything (the content blocker blocks every load but
/// `data:`), neither has a message handler, and none opens a preview, a data detector, a window or a menu.
@MainActor
enum MockWebViews {
    /// The content blocker, compiled once. `nil` when it could not be: no web view is made then, and the frame says the fallback.
    private static var rules: Task<WKContentRuleList?, Never>?

    static func ruleList() async -> WKContentRuleList? {
        if rules == nil {
            rules = Task { @MainActor in
                try? await WKContentRuleListStore.default().compileContentRuleList(forIdentifier: "agency-mock-block-everything-but-data", encodedContentRuleList: MockSandbox.blockEverythingButData)
            }
        }
        return await rules?.value
    }

    static func configuration(rules: WKContentRuleList) -> WKWebViewConfiguration {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = .nonPersistent()
        configuration.defaultWebpagePreferences.allowsContentJavaScript = false
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = false
        configuration.userContentController.add(rules)
        #if os(iOS)
        configuration.dataDetectorTypes = []
        configuration.allowsInlineMediaPlayback = false
        configuration.mediaTypesRequiringUserActionForPlayback = .all
        #endif
        return configuration
    }

    /// The web view that draws the page.
    static func pageView(rules: WKContentRuleList) -> WKWebView {
        let view = WKWebView(frame: .zero, configuration: configuration(rules: rules))
        view.allowsLinkPreview = false
        #if os(iOS)
        view.allowsBackForwardNavigationGestures = false
        view.isOpaque = false
        #endif
        return view
    }
}
#endif
