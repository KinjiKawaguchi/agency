#if canImport(WebKit) && canImport(Network)
import Foundation
import WebKit

/// The web view of one page that runs its scripts, made here and nowhere else, and the only owner of what it needs: its own data store, the content blocker list, the relay's scheme handler.
/// One session is one page: its store is new (never the default one, which the node's view and the old data use) and keeps nothing, and `end()` lets all of it go, so that the next page shares nothing
/// with this one and nothing of a page is left in the app.
///
/// A session is made only when the script gate (`PageScriptGate`) allows scripts: the content blocker list, the relay's two files, the proxy hole read back from the store, and a system at the floor; without any of them there is no view (`init` is `nil`), and the page draws as it does without scripts. Nothing draws a page
/// with one yet.
@MainActor
final class PageSession {
    private(set) var view: WKWebView?
    private let adapter: PageAdapter
    private let delegate: PageDelegate
    private let hooks: Hooks

    /// What the words of the relay reach before the session is whole: the hang watch is made last, with the session to end, and the adapter's closure is made first.
    private final class Hooks {
        var watch: PageHangWatch?
    }

    /// `scheme` is the relay's handler; the default is the app's, which answers the two files, and a test gives another to see what reaches it. `onWord` is told each of the relay's four words
    /// (`PageRelayWord`) as it comes from the relay's own window, and `onNews` the relay's words about the drawn page, each once and only after `drawn`, as they came (`PageNewsGate`; the app reads
    /// them with `PageNews(message:)`), and nothing else; `onEvent` what the web view did that the page asked for and was refused, and a load that failed. The page's data store is a local of this
    /// function: the view's configuration holds it, so it lives as long as the view and not a moment longer. A page that hangs (`PageHangWatch`) is let go in this order: its view out of its window,
    /// `end()`, and then `onHang`, so that what is drawn in its place is drawn when the view is gone.
    init?(
        rules: WKContentRuleList?, files: PageRelayFiles?, proxy: PageProxyHole?, scheme: (any WKURLSchemeHandler)? = nil, onWord: @escaping @MainActor (PageRelayWord) -> Void = { _ in },
        onNews: @escaping @MainActor (String) -> Void = { _ in }, onEvent: @escaping (PageDelegate.Event) -> Void = { _ in }, onHang: @escaping () -> Void = {},
        watchLimits: PageHangWatch.Limits = .standard
    ) {
        let store = WKWebsiteDataStore.nonPersistent()
        proxy?.apply(to: store)
        let gate = PageScriptGate(rulesAreCompiled: rules != nil, proxyIsSet: Self.hasTheHoleProxy(store, of: proxy), holeIsListening: proxy?.isListening == true, relayFilesArePresent: files != nil, systemIsAtFloor: PageScriptGate.runningSystemIsAtFloor)
        guard gate.allowsScripts, let rules, let files, let proxy else { return nil }
        let hooks = Hooks()
        self.hooks = hooks
        let adapter = PageAdapter(onWord: { word in
            hooks.watch?.heard(word)
            onWord(word)
        }, onNews: onNews)
        self.adapter = adapter
        let delegate = PageDelegate(onEvent: onEvent)
        self.delegate = delegate
        view = Self.makeView(store: store, hole: proxy, rules: rules, scheme: scheme ?? PageRelayScheme(files: files), adapter: adapter, delegate: delegate)
        proxy.watch { [weak self] in Task { @MainActor in self?.end() } }
        hooks.watch = PageHangWatch(limits: watchLimits, now: PageHangWatch.secondsSinceStart, wait: { try? await Task.sleep(for: .seconds($0)) }, onHang: { [weak self] in self?.hung(then: onHang) })
    }

    /// The page's view is hidden or shown: a hidden web view's timers are held back, so the watch waits while it is hidden and takes the hidden time out of what the page has been given when it is shown again.
    func viewIsShown(_ isShown: Bool) {
        if isShown { hooks.watch?.resume() } else { hooks.watch?.pause() }
    }

    /// A page that hung is let go in the order that lets the system end its web process: the view leaves its window, the session ends and holds no reference to the view, and only then the host is told. The
    /// view object is freed a moment later, when WebKit lets go of it; on some systems the process then ends at once, and on others it keeps running (agency#4565).
    private func hung(then onHang: () -> Void) {
        view?.removeFromSuperview()
        end()
        onHang()
    }

    /// Whether the store has the one proxy it was given, at the hole's address and with no failover: read back from the store, not assumed from the call that set it.
    static func hasTheHoleProxy(_ store: WKWebsiteDataStore, of hole: PageProxyHole?) -> Bool {
        guard let hole else { return false }
        let proxies = store.proxyConfigurations
        return proxies.count == 1 && proxies.allSatisfy { !$0.allowFailover && $0.debugDescription.hasSuffix(hole.proxyAddress) }
    }

    /// The settings of the page's web view (the plan's table, section 9.2). The relay's own scripts need `allowsContentJavaScript`; what the page's scripts may do is the relay's frame and the
    /// content blocker's.
    static func configuration(store: WKWebsiteDataStore, rules: WKContentRuleList, scheme: any WKURLSchemeHandler, adapter: PageAdapter) -> WKWebViewConfiguration {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = store
        configuration.defaultWebpagePreferences.allowsContentJavaScript = true
        configuration.preferences.javaScriptCanOpenWindowsAutomatically = false
        configuration.preferences.isElementFullscreenEnabled = false
        configuration.userContentController.add(rules)
        adapter.install(on: configuration.userContentController)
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

    private static func makeView(store: WKWebsiteDataStore, hole: PageProxyHole, rules: WKContentRuleList, scheme: any WKURLSchemeHandler, adapter: PageAdapter, delegate: PageDelegate) -> WKWebView {
        let view = PageWebView(frame: .zero, configuration: configuration(store: store, rules: rules, scheme: scheme, adapter: adapter))
        view.hold(hole)
        view.navigationDelegate = delegate
        view.uiDelegate = delegate
        view.allowsLinkPreview = false
        #if os(iOS)
        view.allowsBackForwardNavigationGestures = false
        view.isOpaque = false
        #endif
        return view
    }

    /// Loads the relay: the first and only navigation of the view. The relay says `ready` when it can take a page.
    func loadRelay() {
        guard let view, let url = URL(string: PageRelayFiles.pageAddress) else { return }
        view.load(URLRequest(url: url))
    }

    /// Gives the relay the page: one call, with the page as an argument and never joined into script text. The call is not waited for and holds nothing of the view, the store or the adapter while it
    /// is pending (the form with a completion handler returns at once), so a page that never answers does not keep its view alive: ending the page lets the view go.
    func deliver(html: String, fallback: String, scripts: Bool) {
        let script = "window.postMessage(JSON.stringify({ kind: 'page', html: html, fallback: fallback, scripts: scripts, libraries: [] }), '*')"
        if scripts { hooks.watch?.delivered() }
        view?.callAsyncJavaScript(script, arguments: ["html": html, "fallback": fallback, "scripts": scripts], in: nil, in: .page) { _ in }
    }

    /// Lets the page go: loading stops, the delegates, handlers and scripts are let go, and the view is dropped with the store it was made with. The view holds the proxy hole, so the port is let go when the view is gone and not before. The content blocker list stays on the view until the view is
    /// gone: until the blank page replaces the page (for a page that hangs, until its process is free) the page still runs, and under the list.
    func end() {
        hooks.watch?.stop()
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
