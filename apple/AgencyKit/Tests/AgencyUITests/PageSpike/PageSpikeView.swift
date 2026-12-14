#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import Network
import WebKit

/// The ways the spike draws a page. Each adds or takes away one wall, so that a row says what each wall holds. `control` is a plain web view with none of the app's walls: it must reach the
/// sinks, or a count of nothing means nothing. The `relay…` ones draw the web's relay (`web/public/frame/page.html` and `page.js`, byte for byte, from a scheme handler) as the top document and
/// the page in its nested frame: its policy, its guard and its sandbox are the ones that ship.
enum PageSpikeConfiguration: String, CaseIterable, Sendable {
    case control
    case relay
    case relayRules = "relay+rules"
    case relayRulesProxy = "relay+rules+proxy"
    case rulesAlone = "rules-alone"
    case proxyAlone = "proxy-alone"

    var isRelay: Bool { [.relay, .relayRules, .relayRulesProxy].contains(self) }
    var hasRules: Bool { [.relayRules, .relayRulesProxy, .rulesAlone].contains(self) }
    var hasProxy: Bool { [.relayRulesProxy, .proxyAlone].contains(self) }
}

/// What one page did in one configuration.
struct PageSpikeOutcome: Sendable {
    var says: [String] = []
    var ran: Bool { says.contains("ran") }
    /// The relay's own words that reached the harness (`ready`, `drawn`, ...): where a row that did not run stopped.
    var words: [String] { says.filter { $0.hasPrefix("word:") }.map { String($0.dropFirst(5 + "agency-page-".count)) } }
    /// The row did not run the first time and was run again: the table says so, so that a retry can never turn a wall that failed into a pass unseen.
    var isRetried = false
    var isLoaded = false
    var answered = false
    var counts = PageSpikeSinks.Counts()
}

/// The scheme of the relay's origin, which answers its two files and nothing else (`404` for every other path).
@MainActor
final class PageSpikeScheme: NSObject, WKURLSchemeHandler {
    static let name = "agency-page"
    static let files = ["/frame/page.html": ("page.html", "text/html"), "/frame/page.js": ("page.js", "text/javascript")]

    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        guard let url = task.request.url, url.host == "relay", url.query == nil, let (file, type) = Self.files[url.path], let data = try? PageSpike.relayFile(file) else {
            task.didReceive(HTTPURLResponse(url: task.request.url ?? URL(fileURLWithPath: "/"), statusCode: 404, httpVersion: nil, headerFields: [:])!)
            task.didFinish()
            return
        }
        task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: ["Content-Type": "\(type); charset=utf-8", "Content-Length": String(data.count)])!)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}

/// The delegate of a spike's web view. For the control it lets everything happen as a plain web view does; otherwise it answers as the app's would: a dialog at once with the refusal, a media
/// request with `.deny`, no window, no download, and no navigation after the first load (the relay's nested `about:srcdoc` is allowed once).
@MainActor
final class PageSpikeDelegate: NSObject, WKNavigationDelegate, WKUIDelegate, WKScriptMessageHandler {
    private let isControl: Bool
    private(set) var says: [String] = []
    private(set) var isLoaded = false
    private var topLoads = 0
    private var frameLoads = 0

    init(isControl: Bool) { self.isControl = isControl }

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) { says.append(String(describing: message.body)) }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { isLoaded = true }
    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { isLoaded = true }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { isLoaded = true; says.append("load-failed") }
    func webViewWebContentProcessDidTerminate(_ webView: WKWebView) { says.append("process-terminated") }

    func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
        if isControl { return decisionHandler(.allow) }
        let isMain = navigationAction.targetFrame?.isMainFrame ?? false
        if isMain { topLoads += 1 } else { frameLoads += 1 }
        let isFirst = isMain ? topLoads == 1 : frameLoads == 1 && navigationAction.request.url?.absoluteString == "about:srcdoc"
        if isFirst && !navigationAction.shouldPerformDownload { decisionHandler(.allow) } else { says.append("navigation-cancelled"); decisionHandler(.cancel) }
    }

    func webView(_ webView: WKWebView, decidePolicyFor navigationResponse: WKNavigationResponse, decisionHandler: @escaping @MainActor (WKNavigationResponsePolicy) -> Void) {
        if isControl || navigationResponse.canShowMIMEType { decisionHandler(.allow) } else { says.append("response-cancelled"); decisionHandler(.cancel) }
    }

    func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration, for navigationAction: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? { nil }

    func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor () -> Void) {
        says.append("delegate:alert")
        completionHandler()
    }

    func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor @Sendable (Bool) -> Void) {
        says.append("delegate:confirm")
        completionHandler(false)
    }

    func webView(_ webView: WKWebView, runJavaScriptTextInputPanelWithPrompt prompt: String, defaultText: String?, initiatedByFrame frame: WKFrameInfo, completionHandler: @escaping @MainActor (String?) -> Void) {
        says.append("delegate:prompt")
        completionHandler(nil)
    }

    func webView(_ webView: WKWebView, requestMediaCapturePermissionFor origin: WKSecurityOrigin, initiatedByFrame frame: WKFrameInfo, type: WKMediaCaptureType, decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void) {
        says.append("delegate:media-capture")
        decisionHandler(.deny)
    }
}

@MainActor
enum PageSpikeView {
    /// The rules of the app's content blocker, and the exceptions the relay's shape needs: its two files, one rule each (the blocker's regular expressions have no alternation), and the `blob:` loads a page draws.
    static let rulesJSON = """
    [{"trigger":{"url-filter":".*"},"action":{"type":"block"}},\
    {"trigger":{"url-filter":"^data:"},"action":{"type":"ignore-previous-rules"}},\
    {"trigger":{"url-filter":"^blob:"},"action":{"type":"ignore-previous-rules"}},\
    {"trigger":{"url-filter":"^agency-page://relay/frame/page\\\\.html$"},"action":{"type":"ignore-previous-rules"}},\
    {"trigger":{"url-filter":"^agency-page://relay/frame/page\\\\.js$"},"action":{"type":"ignore-previous-rules"}}]
    """

    static func rules() async -> WKContentRuleList? {
        try? await WKContentRuleListStore.default().compileContentRuleList(forIdentifier: "agency-page-spike-rules", encodedContentRuleList: rulesJSON)
    }

    /// The harness's own script, in a world of its own on the main frame: it hands the harness the words of the page (`agency-spike:…`) and the relay's four.
    static let harnessScript = """
    addEventListener('message', function (event) {
      if (typeof event.data !== 'string') return;
      if (event.data.indexOf('agency-spike:') === 0) window.webkit.messageHandlers.say.postMessage(event.data.slice(13));
      else if (event.data.indexOf('agency-page-') === 0) window.webkit.messageHandlers.say.postMessage('word:' + event.data);
    });
    """

    static let world = WKContentWorld.world(name: "agency-page-spike")

    /// The data store of one configuration: new, never the default, and with the dead proxy where the configuration has it. A store is shared by the rows of its configuration, so that the run does
    /// not start a network process for each row.
    static func store(_ kind: PageSpikeConfiguration, proxyPort: UInt16) -> WKWebsiteDataStore {
        let store = WKWebsiteDataStore.nonPersistent()
        if kind.hasProxy {
            var proxy = ProxyConfiguration(socksv5Proxy: NWEndpoint.hostPort(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: proxyPort) ?? .any))
            proxy.allowFailover = false
            store.proxyConfigurations = [proxy]
        }
        return store
    }

    static func configuration(_ kind: PageSpikeConfiguration, store: WKWebsiteDataStore, rules: WKContentRuleList?, delegate: PageSpikeDelegate) -> WKWebViewConfiguration {
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = store
        configuration.defaultWebpagePreferences.allowsContentJavaScript = true
        configuration.userContentController.add(delegate, contentWorld: world, name: "say")
        configuration.userContentController.addUserScript(WKUserScript(source: harnessScript, injectionTime: .atDocumentStart, forMainFrameOnly: true, in: world))
        if kind != .control {
            configuration.preferences.javaScriptCanOpenWindowsAutomatically = false
            configuration.preferences.isElementFullscreenEnabled = false
            #if os(iOS)
            configuration.allowsInlineMediaPlayback = true
            configuration.mediaTypesRequiringUserActionForPlayback = .all
            configuration.dataDetectorTypes = []
            #endif
        }
        if kind.isRelay { configuration.setURLSchemeHandler(PageSpikeScheme(), forURLScheme: PageSpikeScheme.name) }
        if kind.hasRules, let rules { configuration.userContentController.add(rules) }
        return configuration
    }

    /// One page in one web view: drawn (in the relay's nested frame, or as the top document), left to act for `settle`, asked a question of the app's own to see whether the page's process still
    /// answers, and let go. The counts of the sinks are the change over the run.
    /// A row: run once, and once more if the page did not run (a web content process that was slow to start, a relay that said `ready` late). The counts of both runs are added up, and the row says that it
    /// was retried.
    static func run(page: String, kind: PageSpikeConfiguration, store: WKWebsiteDataStore, sinks: PageSpikeSinks, proxySinks: PageSpikeSinks, rules: WKContentRuleList?) async -> PageSpikeOutcome {
        let first = await attempt(page: page, kind: kind, store: store, sinks: sinks, proxySinks: proxySinks, rules: rules, settle: .milliseconds(600))
        guard !first.ran else { return first }
        var second = await attempt(page: page, kind: kind, store: store, sinks: sinks, proxySinks: proxySinks, rules: rules, settle: .seconds(2))
        second.isRetried = true
        second.counts = PageSpikeSinks.Counts(http: first.counts.http + second.counts.http, udp: first.counts.udp + second.counts.udp, proxy: first.counts.proxy + second.counts.proxy, requests: first.counts.requests + second.counts.requests)
        second.says = first.says.filter { $0.hasPrefix("word:") }.map { "first:" + $0 } + second.says
        return second
    }

    private static func attempt(page: String, kind: PageSpikeConfiguration, store: WKWebsiteDataStore, sinks: PageSpikeSinks, proxySinks: PageSpikeSinks, rules: WKContentRuleList?, settle: Duration) async -> PageSpikeOutcome {
        let before = sinks.snapshot()
        let proxyBefore = proxySinks.snapshot()
        let delegate = PageSpikeDelegate(isControl: kind == .control)
        let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), configuration: configuration(kind, store: store, rules: rules, delegate: delegate))
        view.navigationDelegate = delegate
        view.uiDelegate = delegate
        if kind.isRelay { await drawInRelay(page: page, view: view, delegate: delegate) } else if kind == .control { view.load(URLRequest(url: sinks.serve(page))) } else { view.loadHTMLString(page, baseURL: nil) }
        for _ in 0..<50 where !delegate.isLoaded { try? await Task.sleep(for: .milliseconds(100)) }
        try? await Task.sleep(for: settle)
        let answered = await answers(view, within: 2)
        let after = sinks.snapshot()
        let proxyAfter = proxySinks.snapshot()
        let says = delegate.says
        tearDown(view)
        var outcome = PageSpikeOutcome()
        outcome.says = says
        outcome.isLoaded = delegate.isLoaded
        outcome.answered = answered
        outcome.counts = PageSpikeSinks.Counts(http: after.http - before.http, udp: after.udp - before.udp, proxy: Array(proxyAfter.proxy.dropFirst(proxyBefore.proxy.count)), requests: Array(after.requests.dropFirst(before.requests.count)))
        return outcome
    }

    /// The web view is let go of for good: loading stops, nothing in it can reach the harness, and it is taken to a blank page, so that its process is released with the view and the next row does
    /// not start beside it.
    private static func tearDown(_ view: WKWebView) {
        view.stopLoading()
        view.navigationDelegate = nil
        view.uiDelegate = nil
        view.configuration.userContentController.removeAllScriptMessageHandlers()
        view.configuration.userContentController.removeAllUserScripts()
        view.loadHTMLString("", baseURL: nil)
    }

    /// The relay is loaded from its scheme; when it says `ready`, the app gives it the page as one argument of one call (never as text joined into a script).
    private static func drawInRelay(page: String, view: WKWebView, delegate: PageSpikeDelegate) async {
        view.load(URLRequest(url: URL(string: "\(PageSpikeScheme.name)://relay/frame/page.html")!))
        for _ in 0..<100 where !delegate.says.contains("word:agency-page-ready") { try? await Task.sleep(for: .milliseconds(100)) }
        guard delegate.says.contains("word:agency-page-ready") else { return }
        let script = "window.postMessage(JSON.stringify({ kind: 'page', html: html, fallback: 'fallback', scripts: true, libraries: [] }), '*')"
        // The call is not waited for: a page that hangs the process would hold the harness with it.
        Task { @MainActor in _ = try? await view.callAsyncJavaScript(script, arguments: ["html": page], in: nil, contentWorld: .page) }
    }

    private final class Flag: @unchecked Sendable {
        private let lock = NSLock()
        private var value = false
        func set() { lock.withLock { value = true } }
        var isSet: Bool { lock.withLock { value } }
    }

    /// Whether the page's process answers a question of the app's own in the time given: the app's world, never the page's.
    static func answers(_ view: WKWebView, within seconds: Int) async -> Bool {
        let flag = Flag()
        view.evaluateJavaScript("1", in: nil, in: world) { _ in flag.set() }
        for _ in 0..<(seconds * 10) where !flag.isSet { try? await Task.sleep(for: .milliseconds(100)) }
        return flag.isSet
    }
}
#endif
