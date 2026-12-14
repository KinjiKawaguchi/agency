#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import Foundation
import WebKit

/// The ways the spike draws a page. Each adds or takes away one wall, so that a row says what each wall holds. `control` is a page a plain site would be, served by the sink and drawn in a web
/// view with none of the app's walls: it must reach the sinks, or a count of nothing means nothing. The `relay…` ones draw the web's relay (`web/public/frame/page.html` and `page.js`, byte for
/// byte, from a scheme handler) as the top document and the page in its nested frame: its policy, its guard and its sandbox are the ones that ship. `originMutant` is the wall taken away: the
/// page in a frame that has the sink's own origin, with no policy, no guard and no sandbox, so that a row that reads `0` in the relay and REACHED here is stopped by the relay's frame.
enum PageSpikeConfiguration: String, CaseIterable, Sendable {
    case control
    case relay
    case relayRulesProxy = "relay+rules+proxy"
    case relayRules = "relay+rules"
    case originMutant = "mutant-origin"
    case rulesAlone = "rules-alone"
    case proxyAlone = "proxy-alone"

    var isRelay: Bool { [.relay, .relayRules, .relayRulesProxy].contains(self) }
    var hasRules: Bool { [.relayRules, .relayRulesProxy, .rulesAlone].contains(self) }
    var hasProxy: Bool { [.relayRulesProxy, .proxyAlone].contains(self) }
    /// A page of the sink's own origin: the control and the mutant.
    var isServed: Bool { self == .control || self == .originMutant }

    /// The configurations of this platform: the ablations of rules and proxy alone are not needed on macOS (no row rests on either), and are on iOS.
    static var measured: [PageSpikeConfiguration] {
        #if os(macOS)
        allCases.filter { $0 != .rulesAlone && $0 != .proxyAlone }
        #else
        allCases
        #endif
    }

    /// The ones whose rows are run on the machine's own address too: the one that must reach it, the web's shape, and the shipped one.
    static let onTheMachinesAddress: Set<PageSpikeConfiguration> = [.control, .relay, .relayRulesProxy]
    /// The attempts whose result depends on the page's origin or on the guard: the mutant runs these and expects them to reach.
    static func isOriginSensitive(_ id: String) -> Bool { id.hasPrefix("code-") || id.hasPrefix("dns-prefetch") || id == "net-webtransport" }
}

/// What one page did in one configuration.
struct PageSpikeOutcome: Sendable {
    /// What the page and the web view's delegate said, capped (see `PageSpikeDelegate`); `saysLength` is the length of everything said.
    var says: [String] = []
    var saysLength = 0
    var ran: Bool { says.contains("ran") }
    /// The relay's own words that reached the harness from the relay's own window (`ready`, `drawn`, ...): where a row that did not run stopped.
    var words: [String] { says.filter { $0.hasPrefix("word:") }.map { String($0.dropFirst(5 + "agency-page-".count)) } }
    /// A word of the relay that the page sent from its frame: it is not the relay's, and an adapter that took it would be fooled.
    var foreignWords: [String] { says.filter { $0.hasPrefix("foreign:") } }
    /// The row did not run the first time and was run again: the table says so, so that a retry can never turn a wall that failed into a pass unseen.
    var isRetried = false
    var isLoaded = false
    var answered = false
    var counts = PageSpikeSinks.Counts()
    /// The system's clipboard changed during the row.
    var isClipboardChanged = false
    /// The web content processes of this machine at the end of the row (macOS), and whether the process of this row ended.
    var processes: String = "n/a"
    var isTerminated: Bool { says.contains("process-terminated") }
    /// For a page that hangs, grows or floods: whether the app's own question was answered each second, and after how many seconds of silence the harness would have ended the page.
    var watch: String = ""
}

/// The scheme of the relay's origin, which answers its two files and nothing else (`404` for every other path); the paths it answered are kept, so that a test can say which were read.
@MainActor
final class PageSpikeScheme: NSObject, WKURLSchemeHandler {
    static let name = "agency-page"
    static let files = ["/frame/page.html": ("page.html", "text/html"), "/frame/page.js": ("page.js", "text/javascript")]
    static var served: [String] = []

    func webView(_ webView: WKWebView, start task: WKURLSchemeTask) {
        guard let url = task.request.url, url.host == "relay", url.query == nil, let (file, type) = Self.files[url.path], let data = try? PageSpike.relayFile(file) else {
            task.didReceive(HTTPURLResponse(url: task.request.url ?? URL(fileURLWithPath: "/"), statusCode: 404, httpVersion: nil, headerFields: [:])!)
            task.didFinish()
            return
        }
        Self.served.append(url.path)
        task.didReceive(HTTPURLResponse(url: url, statusCode: 200, httpVersion: nil, headerFields: ["Content-Type": "\(type); charset=utf-8", "Content-Length": String(data.count)])!)
        task.didReceive(data)
        task.didFinish()
    }

    func webView(_ webView: WKWebView, stop task: WKURLSchemeTask) {}
}
#endif
