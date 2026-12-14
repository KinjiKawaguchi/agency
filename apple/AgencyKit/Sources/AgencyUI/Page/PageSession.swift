#if canImport(WebKit)
import Foundation
import WebKit

/// The web view of one page that runs its scripts, made here and nowhere else, and the only owner of what it needs: its own data store, the content blocker list, the relay's scheme handler.
/// One session is one page: its store is new (never the default one, which the node's view and the old data use) and keeps nothing, and `end()` lets all of it go, so that the next page shares nothing
/// with this one and nothing of a page is left in the app.
///
/// A session is made only with the content blocker list and the relay's two files; without either there is no view (`init` is `nil`), and the page draws as it does without scripts. Nothing draws a page
/// with one yet.
@MainActor
final class PageSession {
    private(set) var view: WKWebView?

    /// `scheme` is the relay's handler; the default is the app's, which answers the two files, and a test gives another to see what reaches it. The page's data store is a local of this function: the
    /// view's configuration holds it, so it lives as long as the view and not a moment longer.
    init?(rules: WKContentRuleList?, files: PageRelayFiles?, scheme: (any WKURLSchemeHandler)? = nil) {
        guard let rules, let files else { return nil }
        view = Self.makeView(store: WKWebsiteDataStore.nonPersistent(), rules: rules, scheme: scheme ?? PageRelayScheme(files: files))
    }

    /// The settings of the page's web view (the plan's table, section 9.2). The relay's own scripts need `allowsContentJavaScript`; what the page's scripts may do is the relay's frame and the
    /// content blocker's.
    static func configuration(store: WKWebsiteDataStore, rules: WKContentRuleList, scheme: any WKURLSchemeHandler) -> WKWebViewConfiguration {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = store
        configuration.defaultWebpagePreferences.allowsContentJavaScript = true
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = false
        configuration.preferences.isElementFullscreenEnabled = false
        configuration.userContentController.add(rules)
        configuration.setURLSchemeHandler(scheme, forURLScheme: PageRelayFiles.scheme)
        #if os(iOS)
        configuration.dataDetectorTypes = []
        configuration.allowsInlineMediaPlayback = true
        configuration.mediaTypesRequiringUserActionForPlayback = .all
        configuration.allowsAirPlayForMediaPlayback = false
        configuration.allowsPictureInPictureMediaPlayback = false
        #endif
        return configuration
    }

    private static func makeView(store: WKWebsiteDataStore, rules: WKContentRuleList, scheme: any WKURLSchemeHandler) -> WKWebView {
        let view = WKWebView(frame: .zero, configuration: configuration(store: store, rules: rules, scheme: scheme))
        view.allowsLinkPreview = false
        #if os(iOS)
        view.allowsBackForwardNavigationGestures = false
        view.isOpaque = false
        #endif
        return view
    }

    /// Lets the page go: loading stops, the delegates, handlers and scripts are let go, and the view is dropped with the store it was made with. The content blocker list stays on the view until the view is
    /// gone: until the blank page replaces the page (for a page that hangs, until its process is free) the page still runs, and under the list.
    func end() {
        guard let view else { return }
        view.stopLoading()
        view.navigationDelegate = nil
        view.uiDelegate = nil
        view.configuration.userContentController.removeAllScriptMessageHandlers()
        view.configuration.userContentController.removeAllUserScripts()
        view.loadHTMLString("", baseURL: nil)
        self.view = nil
    }
}
#endif
