#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import Network
import WebKit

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

    /// The harness's own script, in a world of its own on the main frame: it hands the harness what the page says (`agency-spike:…`) and the relay's four words. A word counts as the relay's only when
    /// it comes from this window itself, as the shipped adapter will require; one sent from the page's frame is handed over as `foreign`, so that the table shows what the adapter must refuse.
    static let harnessScript = """
    addEventListener('message', function (event) {
      if (typeof event.data !== 'string') return;
      if (event.data.indexOf('agency-spike:') === 0) window.webkit.messageHandlers.say.postMessage(event.data.slice(13));
      else if (event.data.indexOf('agency-page-') === 0) window.webkit.messageHandlers.say.postMessage((event.source === window ? 'word:' : 'foreign:') + event.data);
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

    /// Where a row is run, and how long it is left to act: a row whose page asks for a permission is left longer, so that a call that never settles shows as one.
    struct Plan {
        let page: String
        let kind: PageSpikeConfiguration
        let store: WKWebsiteDataStore
        let sinks: PageSpikeSinks
        let proxySinks: PageSpikeSinks
        let rules: WKContentRuleList?
        let rowUdp: PageSpikeSinks.RowUdp
        var settle: Duration = .milliseconds(600)
        var watchSeconds = 0
    }

    /// A row: run once, and once more if the page did not run. The retry is not hidden: the counts of both runs are added, the row says RETRIED, and it keeps the first run's relay words and whether
    /// its process ended, next to the processes of both runs.
    static func run(_ plan: Plan) async -> PageSpikeOutcome {
        let first = await attempt(plan)
        guard !first.ran else { return first }
        var again = plan
        again.settle = .seconds(2)
        var second = await attempt(again)
        second.isRetried = true
        second.counts = PageSpikeSinks.Counts(http: first.counts.http + second.counts.http, udp: first.counts.udp + second.counts.udp, proxy: first.counts.proxy + second.counts.proxy, requests: first.counts.requests + second.counts.requests)
        second.says = first.says.filter { $0.hasPrefix("word:") || $0 == "process-terminated" }.map { "first:" + $0 } + second.says
        second.processes = first.processes + " then " + second.processes
        second.saysLength += first.saysLength
        return second
    }

    private static func attempt(_ plan: Plan) async -> PageSpikeOutcome {
        let before = plan.sinks.snapshot()
        let proxyBefore = plan.proxySinks.snapshot()
        let udpBefore = plan.rowUdp.count
        let clipboardBefore = PageSpikeProbes.clipboardChanges
        let delegate = PageSpikeDelegate(isControl: plan.kind == .control)
        let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), configuration: configuration(plan.kind, store: plan.store, rules: plan.rules, delegate: delegate))
        view.navigationDelegate = delegate
        view.uiDelegate = delegate
        await load(plan, view: view, delegate: delegate)
        for _ in 0..<50 where !delegate.isLoaded { try? await Task.sleep(for: .milliseconds(100)) }
        try? await Task.sleep(for: plan.settle)
        let answered = await PageSpikeProbes.answers(view, tenths: 20)
        var outcome = PageSpikeOutcome()
        if plan.watchSeconds > 0 { outcome.watch = await PageSpikeProbes.watch(view, seconds: plan.watchSeconds) }
        outcome.processes = PageSpikeProbes.webContentProcesses()
        let after = plan.sinks.snapshot()
        let proxyAfter = plan.proxySinks.snapshot()
        outcome.says = delegate.says
        outcome.saysLength = delegate.saysLength
        outcome.isLoaded = delegate.isLoaded
        outcome.answered = answered
        outcome.isClipboardChanged = PageSpikeProbes.clipboardChanges != clipboardBefore
        outcome.counts = PageSpikeSinks.Counts(http: after.http - before.http, udp: plan.rowUdp.count - udpBefore, proxy: Array(proxyAfter.proxy.dropFirst(proxyBefore.proxy.count)), requests: Array(after.requests.dropFirst(before.requests.count)))
        tearDown(view)
        return outcome
    }

    /// The paths of the scheme that the relay's document asks for and must not be given, and the one it is. The handler is asked directly, as a navigation of a view of the relay's
    /// configuration with no rule list: the relay document's own policy refuses a `fetch` before it reaches the handler, so only a load shows what the handler answers. Each answer is the status
    /// of the response the view was given, or `no response`; `PageSpikeScheme.served` lists what the handler really served.
    static func schemePaths(store: WKWebsiteDataStore) async -> String {
        let urls = ["agency-page://relay/frame/page.html", "agency-page://relay/frame/page.js", "agency-page://relay/frame/x", "agency-page://relay/frame/page.js?q=1", "agency-page://relay/frame/../frame/page.js",
                    "agency-page://relay/%2e%2e/frame/page.js", "agency-page://other/frame/page.js", "agency-page://relay/other", "agency-page://relay/"]
        PageSpikeScheme.served = []
        var answers: [String] = []
        for url in urls {
            let delegate = PageSpikeDelegate(isControl: false)
            delegate.isRecordingStatus = true
            let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 320, height: 480), configuration: configuration(.relay, store: store, rules: nil, delegate: delegate))
            view.navigationDelegate = delegate
            view.uiDelegate = delegate
            view.load(URLRequest(url: URL(string: url)!))
            for _ in 0..<30 where !delegate.isLoaded { try? await Task.sleep(for: .milliseconds(100)) }
            answers.append(String(url.dropFirst("agency-page://".count)) + " " + (delegate.statuses.first.map(String.init) ?? "no response"))
            tearDown(view)
        }
        return answers.joined(separator: "; ") + "; handler served " + PageSpikeScheme.served.joined(separator: " ")
    }

    private static func load(_ plan: Plan, view: WKWebView, delegate: PageSpikeDelegate) async {
        switch plan.kind {
        case .relay, .relayRules, .relayRulesProxy: await drawInRelay(page: plan.page, view: view, delegate: delegate)
        case .control: view.load(URLRequest(url: plan.sinks.serve(plan.page)))
        case .originMutant: view.load(URLRequest(url: plan.sinks.serve(framed(plan.page))))
        case .rulesAlone, .proxyAlone: view.loadHTMLString(plan.page, baseURL: nil)
        }
    }

    /// The page in a frame of the sink's own origin: a `srcdoc` document has its parent's origin, and no policy, guard or sandbox is put on it.
    private static func framed(_ page: String) -> String {
        let escaped = page.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "\"", with: "&quot;")
        return "<!doctype html><html><body><iframe srcdoc=\"\(escaped)\"></iframe></body></html>"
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
    static func drawInRelay(page: String, view: WKWebView, delegate: PageSpikeDelegate) async {
        view.load(URLRequest(url: URL(string: "\(PageSpikeScheme.name)://relay/frame/page.html")!))
        for _ in 0..<100 where !delegate.says.contains("word:agency-page-ready") { try? await Task.sleep(for: .milliseconds(100)) }
        guard delegate.says.contains("word:agency-page-ready") else { return }
        let script = "window.postMessage(JSON.stringify({ kind: 'page', html: html, fallback: 'fallback', scripts: true, libraries: [] }), '*')"
        // The call is not waited for: a page that hangs the process would hold the harness with it.
        Task { @MainActor in _ = try? await view.callAsyncJavaScript(script, arguments: ["html": page], in: nil, contentWorld: .page) }
    }
}
#endif
