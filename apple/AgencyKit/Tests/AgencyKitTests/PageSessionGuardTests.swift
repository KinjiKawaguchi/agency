import Foundation
import Testing

/// A page that runs its scripts is drawn only in the web view `PageSession` makes (agency#4111). WebKit is not compiled on Linux, so the source is read here, as `MockSandboxGuardTests` does: each
/// setting is there, and nothing that would give a page a store that is not its own, a window, or an inspector is. `PageSessionTests` (on a Mac) runs a session and is the stronger test.
@Suite("A page's web view is made under the plan's settings")
struct PageSessionGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The page folder (the session and what it is made of, which the probe app is built from) and the folder of what puts a page on a screen (the host, the block, the frame's view).
    private static let pageFolder = "AgencyKit/Sources/AgencyUI/Page"
    private static let screenFolder = "AgencyKit/Sources/AgencyUI/PageScreen"

    private static func sources() -> [String: String] { sources(in: [pageFolder, screenFolder]) }

    private static func sources(in folders: [String]) -> [String: String] {
        let files = folders.flatMap { folder in (try? FileManager.default.contentsOfDirectory(at: root().appendingPathComponent(folder), includingPropertiesForKeys: nil)) ?? [] }
        return Dictionary(files.filter { $0.pathExtension == "swift" }.map { ($0.lastPathComponent, TicketsScreenGuardTests.code((try? String(contentsOf: $0, encoding: .utf8)) ?? "")) }, uniquingKeysWith: { first, _ in first })
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("PageSession.swift", "configuration.websiteDataStore = store", "the view uses that store"),
        ("PageSession.swift", "configuration.defaultWebpagePreferences.allowsContentJavaScript = true", "the relay's own script runs; what the page's scripts may do is the relay's frame and the blocker's"),
        ("PageSession.swift", "configuration.preferences.javaScriptCanOpenWindowsAutomatically = false", "nothing opens a window"),
        ("PageSession.swift", "configuration.preferences.isElementFullscreenEnabled = false", "no element goes full screen"),
        ("PageSession.swift", "configuration.userContentController.add(rules)", "the content blocker is on the view"),
        ("PageSession.swift", "configuration.setURLSchemeHandler(scheme, forURLScheme: PageRelayFiles.scheme)", "the relay is served by the handler the view is given"),
        ("PageSession.swift", "configuration: configuration(store: store, rules: rules, scheme: scheme, adapter: adapter)", "the view is made from a configuration that has the list and the adapter, before the view exists"),
        ("PageSession.swift", "scheme ?? PageRelayScheme(files: files)", "the view's handler is the app's handler of two files unless a test gives another"),
        ("PageSession.swift", "let store = WKWebsiteDataStore.nonPersistent()", "the store is made for the view and held by its configuration alone, so it goes with the view"),
        ("PageSession.swift", "configuration.dataDetectorTypes = []", "no phone number, address or date is made a link (iOS)"),
        ("PageSession.swift", "configuration.allowsInlineMediaPlayback = true", "a video plays inside the page, not in the system's full-screen player over the app (iOS)"),
        ("PageSession.swift", "configuration.mediaTypesRequiringUserActionForPlayback = .all", "no media plays without the owner's tap (iOS)"),
        ("PageSession.swift", "configuration.allowsAirPlayForMediaPlayback = false", "no AirPlay (iOS)"),
        ("PageSession.swift", "configuration.allowsPictureInPictureMediaPlayback = false", "no picture in picture (iOS)"),
        ("PageSession.swift", "view.allowsLinkPreview = false", "no preview (force-click and long-press)"),
        ("PageSession.swift", "view.allowsBackForwardNavigationGestures = false", "no swipe back out of the page (iOS)"),
        ("PageSession.swift", "view.navigationDelegate = delegate", "the web view's navigations are answered by the delegate of refusals"),
        ("PageSession.swift", "view.uiDelegate = delegate", "and so are its dialogs, windows and devices"),
        ("PageSession.swift", "guard gate.allowsScripts, let rules, let files, let proxy else { return nil }", "no session unless the gate allows scripts"),
        ("PageSession.swift", "proxyIsSet: Self.hasTheHoleProxy(store, of: proxy)", "the gate reads the proxy back from the store"),
        ("PageSession.swift", "holeIsListening: proxy?.isListening == true", "and asks the hole whether the app still holds its port"),
        ("PageSession.swift", "$0.debugDescription.hasSuffix(hole.proxyAddress)", "the proxy of the store is at the hole's address"),
        ("PageSession.swift", "return proxies.count == 1 && proxies.allSatisfy { !$0.allowFailover &&", "one proxy, no failover"),
        ("PageSession.swift", "proxy.watch { [weak self] in Task { @MainActor in self?.end() } }", "a listener that is lost ends the page"),
        ("PageSession.swift", "systemIsAtFloor: PageScriptGate.runningSystemIsAtFloor", "the gate asks the running system"),
        ("PageScriptGate.swift", "var allowsScripts: Bool { rulesAreCompiled && proxyIsSet && holeIsListening && relayFilesArePresent && systemIsAtFloor }", "all five, none left out"),
        ("PageProxyHole.swift", "default: watcher.tell(state)", "a state after ready goes to the watcher"),
        ("PageProxyHole.swift", "guard case .failed = state else { return }", "only a failure is a loss"),
        ("PageSession.swift", "hooks.watch?.heard(word)", "the relay's words are the watch's signs"),
        ("PageSession.swift", "if scripts { hooks.watch?.delivered() }", "a page with scripts is watched from the moment it is given"),
        ("PageHost.swift", "session.deliver(html: page.html, fallback: page.fallback, scripts: true)", "a page's scripts are turned on in the host, with the author's text as it is, and nowhere else"),
        ("PageHost.swift", "guard keeper.takeSlot() else { return letGo(.scriptsAreOff) }", "no session is made unless the run's cap has a slot: pages counted and pages running are under the limit"),
        ("PageHost.swift", "letGo(.hung, mayStillBurn: true)", "a page that hung counts against the run's cap"),
        ("PageHost.swift", "PageBurn.mayStillBurn(isGivenScripts: isDelivered,", "a page let go any other way counts when it was given its scripts and may still burn"),
        ("PageHost.swift", "keeper.releaseSlot(mayStillBurn: mayStillBurn)", "a page's slot is given back when it is let go"),
        ("PageHost.swift", "guard state == .starting else { made?.end(); return }", "a session made for a screen that closed meanwhile is ended at once"),
        ("PageHost.swift", "[weak self] word in self?.heard(word)", "the session's closures hold the host weakly"),
        ("PageSession.swift", "hooks.watch?.stop()", "ending the page stops the watch"),
        ("PageSession.swift", "onHang: { [weak self] in self?.hung(then: onHang) })", "the watch holds no strong reference to the session"),
        ("PageSession.swift", "view?.removeFromSuperview() end() onHang()", "a hung page is let go in order: out of its window, ended, and then the host is told"),
        ("PageHangWatch.swift", "loop = Task { [weak self] in", "the watch's loop holds the watch weakly, so a session that is gone is not kept by it"),
        ("PageHangWatch.swift", "guard moment - hiddenSince > limits.hidden else { return false }", "a hidden page is judged by how long it stays hidden and not by its beats, which are held back"),
        ("PageHangWatch.swift", "case .drawn(let lastSign): phase = .drawn(lastSign: lastSign + (moment - max(hiddenSince, lastSign)))", "the time a page was hidden is taken out of what it has been given, so short shown spans add up"),
        ("PageHangWatch.swift", "case .waitingForDrawn(let since): phase = .waitingForDrawn(since: since + (moment - max(hiddenSince, since)))", "the time to draw counts the shown time only"),
        ("PageSession.swift", "if isShown { hooks.watch?.resume() } else { hooks.watch?.pause() }", "the screen tells the session when the view is hidden or shown"),
        ("PageHangWatch.swift", "if self.hasTold() { return }", "the loop ends when it has told"),
        ("PageSession.swift", "proxy?.apply(to: store)", "the page's store has the proxy"),
        ("PageSession.swift", "makeView(store: store, hole: proxy, rules: rules,", "the view is made with the hole, which it holds"),
        ("PageSession.swift", "view.hold(hole)", "the page's view is the one that holds the hole"),
        ("PageWebView.swift", "private var hole: PageProxyHole?", "the view holds the hole, so the port is held while the view lives"),
        ("PageWebView.swift", "self.hole = hole", "and it is the one it was made with"),
        ("PageProxyHole.swift", "proxy.allowFailover = false", "a proxy that cannot be used is not a reason to go to the network direct"),
        ("PageProxyHole.swift", "store.proxyConfigurations = [proxy]", "the store sends everything to the proxy"),
        ("PageProxyHole.swift", "connection.cancel()", "the port closes every connection at once"),
        ("PageProxyHole.swift", "NWEndpoint.hostPort(host: NWEndpoint.Host(\"127.0.0.1\"), port: .any)", "the port is on the loopback address only, and a free one"),
        ("PageProxyHole.swift", "deinit { listener.cancel() }", "a hole that nothing holds lets its port go"),
        ("PageSession.swift", "view.stopLoading()", "ending a page stops its loading"),
        ("PageSession.swift", "view.navigationDelegate = nil", "and lets go of its delegates"),
        ("PageSession.swift", "view.uiDelegate = nil", "and lets go of its delegates"),
        ("PageSession.swift", "view.configuration.userContentController.removeAllScriptMessageHandlers()", "and of its message handlers"),
        ("PageSession.swift", "view.configuration.userContentController.removeAllUserScripts()", "and of its scripts"),
        ("PageSession.swift", "self.view = nil", "and drops the view itself"),
        ("PageSession.swift", "adapter.install(on: configuration.userContentController)", "the relay's words come through the adapter, and nothing else is a channel from the page"),
        ("PageSession.swift", "in: nil, in: .page) { _ in }", "the call that gives the page is not waited for and holds nothing of the view while it is pending"),
        ("PageRelayWord.swift", "guard let text = message as? String, let word = Self(rawValue: text) else { return nil }", "a word is a string that is exactly one of the four"),
        ("PageDelegate.swift", "completionHandler(false)", "a page's confirm is answered no"),
        ("PageDelegate.swift", "decisionHandler(.deny)", "a page's request for the camera or the microphone is denied"),
        ("PageDelegate.swift", "windowFeatures: WKWindowFeatures) -> WKWebView? { nil }", "no window opens for a page"),
        ("PageDelegate.swift", "decisionHandler(navigationResponse.canShowMIMEType ? .allow : .cancel)", "a response is shown or cancelled, never saved as a download"),
        ("PageDelegate.swift", "completionHandler(nil)", "a page's prompt and file picker are answered with nothing"),
        ("PageDelegate.swift", "initiatedByFrame frame: WKFrameInfo, decisionHandler: @escaping @MainActor (WKPermissionDecision) -> Void) { decisionHandler(.deny) }", "a page's request for device motion is denied (iOS)"),
        ("PageDelegate.swift", "guard let frame = navigationAction.targetFrame else {", "a navigation with no target frame is a new window and is refused, not read as a frame's"),
        ("PageNavigation.swift", "guard !hasLoadedRelay, address == PageRelayFiles.pageAddress else { return (false, self) }", "the relay's page loads once, and only that address, in the main frame"),
        ("PageNavigation.swift", "guard hasLoadedRelay, !hasLoadedFrame, address == Self.frameAddress else { return (false, self) }", "the page's frame loads once, after the relay, and only as a srcdoc"),
        ("PageAdapter.swift", "event.source !== window", "a word counts only from the relay's own window, never from the page's frame"),
        ("PageAdapter.swift", "typeof event.data !== 'string'", "only text is a word"),
        ("PageAdapter.swift", "if (words.indexOf(event.data) < 0 && !isAbout(event.data)) return;", "the script forwards only the four, and the two words about the page"),
        ("PageAdapter.swift", "return data.length <= most && about.some(function (word) { return data.indexOf(word) === 0; });", "a word about the page is one of the two, within the longest message"),
        ("PageAdapter.swift", "forMainFrameOnly: true", "the script is on the relay's window and not on a frame of the page"),
        ("PageAdapter.swift", "controller.addUserScript(WKUserScript(source: Self.source, injectionTime: .atDocumentStart, forMainFrameOnly: true, in: Self.world))", "the script is in a world of the app's own, from the start of the document"),
        ("PageAdapter.swift", "controller.add(self, contentWorld: Self.world, name: Self.name)", "the handler is in that world only"),
        ("PageAdapter.swift", "guard message.frameInfo.isMainFrame else { return }", "the app reads only what arrives from the main frame"),
        ("PageAdapter.swift", "if let word = PageRelayWord(from: message.body) {", "and reads it again: one of the four"),
        ("PageAdapter.swift", "} else if let text = message.body as? String, let news = gate.taking(text) {", "or a word about the page that the gate lets through"),
        ("PageNewsGate.swift", "guard isDrawn, message.utf16.count <= Self.mostCharacters, let word = Self.word(of: message), !taken.contains(word) else { return nil }", "a word about the page counts only once the page is drawn, and each only once"),
    ]

    /// What the page folder never says: the default data store (the node's view and the old data use it), a store that keeps things, a pool shared between pages, an inspector, a window.
    static let forbidden: [(code: String, why: String)] = [
        ("WKWebsiteDataStore.default()", "a page's store is never the default one"),
        ("WKWebsiteDataStore(forIdentifier", "a page's store keeps nothing"),
        ("WKProcessPool", "no pool is shared between pages"),
        ("isInspectable", "a page is never inspectable"),
        ("createWebViewWith", "no window opens for a page"),
        ("removeAllContentRuleLists", "the list stays on a page's view until the view is gone: a page that has not stopped yet runs under it"),
        ("private let store", "a store kept by the session would outlive the view and keep the page's cookies and storage"),
        ("allowFailover = true", "no failover to the network direct"),
        ("proxy.close()", "the session never lets the port go itself: the view does, when it is gone"),
        ("await view", "the call that gives the page never waits holding the view: a page that hangs would keep its view alive"),
        ("await self.view", "the call that gives the page never waits holding the view: a page that hangs would keep its view alive"),
    ]

    /// What only the page folder never says: a module of the app's. The folder builds on its own, because apple-page-tests.yml compiles the probe from its files alone; the folder of the host
    /// (`PageScreen`) is on the app's side and imports the modules it needs.
    static let forbiddenInPageFolder: [(code: String, why: String)] = [
        ("import Agency", "the page folder builds on its own, with no module of the app's: apple-page-tests.yml compiles the probe from its files alone"),
    ]

    static func presentInPageFolder(in files: [String: String]) -> [String] {
        files.keys.sorted().flatMap { name in
            forbiddenInPageFolder.filter { (files[name] ?? "").contains($0.code) }.map { "\(name): \($0.code) (\($0.why))" }
        }
    }

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    /// The one file that may say a forbidden word, because it is where the refusal is: the delegate answers a page's request for a window with `nil`, and the line that does is required above.
    static let allowedIn = ["createWebViewWith": "PageDelegate.swift"]

    static func present(in files: [String: String]) -> [String] {
        files.keys.sorted().flatMap { name in
            forbidden.filter { allowedIn[$0.code] != name && (files[name] ?? "").contains($0.code) }.map { "\(name): \($0.code) (\($0.why))" }
        }
    }

    @Test("every setting of the page's view is there")
    func settingsAreThere() {
        let files = Self.sources()
        #expect(files["PageSession.swift"] != nil, "the scan sees the sources: \(files.keys.sorted())")
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("nothing in the page folder gives a page a store that is not its own, a pool, an inspector or a window")
    func nothingForbidden() {
        #expect(Self.present(in: Self.sources()).isEmpty, Comment(rawValue: Self.present(in: Self.sources()).joined(separator: "\n")))
        let pageFolder = Self.sources(in: [Self.pageFolder])
        #expect(pageFolder["PageSession.swift"] != nil && pageFolder["PageHost.swift"] == nil, "the scan of the page folder alone sees the page folder and not the host's")
        #expect(Self.presentInPageFolder(in: pageFolder).isEmpty, Comment(rawValue: Self.presentInPageFolder(in: pageFolder).joined(separator: "\n")))
    }

    @Test("a module of the app's is caught in the page folder and is no fault in the host's folder")
    func appModulesOnlyInTheHostFolder() {
        #expect(Self.presentInPageFolder(in: ["PageSession.swift": "import AgencyModel"]).count == 1)
        #expect(Self.presentInPageFolder(in: ["PageSession.swift": "import AgencyAPI"]).count == 1)
        #expect(Self.presentInPageFolder(in: ["PageSession.swift": "import WebKit"]).isEmpty)
        #expect(Self.present(in: ["PageHost.swift": "import AgencyAPI import AgencyModel import AgencyKit"]).isEmpty, "the host's folder is scanned with the other rules only")
    }

    private static let packageSources = "AgencyKit/Sources"

    /// Every Swift file under the package's sources, by its path from there, without its comment lines.
    private static func everySource() -> [String: String] {
        let base = root().appendingPathComponent(packageSources)
        guard let files = FileManager.default.enumerator(at: base, includingPropertiesForKeys: nil) else { return [:] }
        var sources: [String: String] = [:]
        for case let file as URL in files where file.pathExtension == "swift" {
            sources[String(file.path.dropFirst(base.path.count + 1))] = TicketsScreenGuardTests.code((try? String(contentsOf: file, encoding: .utf8)) ?? "")
        }
        return sources
    }

    /// What is between the brackets of each call of `PageSession(` in the code, with whatever is inside a bracket of its own taken out, so that a label of a nested call is not the call's.
    static func arguments(ofCallsIn code: String, matching pattern: String) -> [String] {
        guard let start = try? NSRegularExpression(pattern: pattern) else { return [] }
        let characters = Array(code)
        return start.matches(in: code, range: NSRange(code.startIndex..., in: code)).map { match in
            var depth = 1
            var flat = ""
            var index = code.distance(from: code.startIndex, to: Range(match.range, in: code)?.upperBound ?? code.endIndex)
            while index < characters.count, depth > 0 {
                let character = characters[index]
                if "([{".contains(character) { depth += 1 } else if ")]}".contains(character) { depth -= 1 } else if depth == 1 { flat.append(character) }
                index += 1
            }
            return flat
        }
    }

    /// A call of the session's initializer, spelled with its type or with `.init`; and a call of `.init(` that is not of that type's own spelling, which is how the same call is written when the type is known.
    private static let sessionCall = #"(?<![A-Za-z0-9_])PageSession(?:\.init)?\("#
    private static let otherInit = #"(?<!PageSession)\.init\("#

    /// The ways code outside the session's own file could make a page's view with another handler than the app's: a call of the session's initializer that passes `scheme:`, and a call of its static
    /// configuration, which takes any handler and carries none of the view's other settings.
    static func misuses(in files: [String: String]) -> [String] {
        files.keys.sorted().flatMap { path -> [String] in
            let code = files[path] ?? ""
            var found = arguments(ofCallsIn: code, matching: sessionCall).filter { $0.contains("scheme:") }.map { _ in "\(path): PageSession( is given scheme:" }
            found += arguments(ofCallsIn: code, matching: otherInit).filter { $0.contains("files:") && $0.contains("scheme:") }.map { _ in "\(path): an .init( is given files: and scheme:" }
            if !path.hasSuffix("/PageSession.swift"), code.contains("PageSession.configuration(") { found.append("\(path): PageSession.configuration( is called outside PageSession.swift") }
            return found
        }
    }

    @Test("no call of the session passes a handler of its own, and its configuration is made only inside it")
    func noOtherHandler() {
        let files = Self.everySource()
        #expect(files["AgencyUI/Page/PageSession.swift"] != nil && files.count > 50, "the scan sees every source of the package: \(files.count) files")
        #expect(Self.misuses(in: files).isEmpty, Comment(rawValue: Self.misuses(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a handler passed to the session, and a configuration made outside it, and not a label of a nested call or a comment")
    func misuseScanSees() {
        #expect(Self.misuses(in: ["A.swift": "let s = PageSession(rules: r, files: f, scheme: x)"]) == ["A.swift: PageSession( is given scheme:"])
        #expect(Self.misuses(in: ["A.swift": "let s = PageSession(rules: r, files: f, onWord: { word in log(scheme: word) })"]).isEmpty)
        #expect(Self.misuses(in: ["A.swift": "let s = PageSession(rules: make(scheme: 1), files: f)"]).isEmpty)
        #expect(Self.misuses(in: ["A.swift": "let s = NotPageSession(rules: r, scheme: x)"]).isEmpty)
        #expect(Self.misuses(in: ["A.swift": "let s = PageSession.init(rules: r, files: f, scheme: x)"]) == ["A.swift: PageSession( is given scheme:"])
        #expect(Self.misuses(in: ["A.swift": "let s: PageSession? = .init(rules: r, files: f, scheme: x)"]) == ["A.swift: an .init( is given files: and scheme:"])
        #expect(Self.misuses(in: ["A.swift": "let s: PageSession? = .init(rules: r, files: f)"]).isEmpty)
        #expect(Self.misuses(in: ["A.swift": "let p = Point.init(x: 1, scheme: s)"]).isEmpty)
        #expect(Self.misuses(in: ["A.swift": "let c = PageSession.configuration(store: s, rules: r, scheme: x, adapter: a)"]) == ["A.swift: PageSession.configuration( is called outside PageSession.swift"])
        #expect(Self.misuses(in: ["Page/PageSession.swift": "let c = PageSession.configuration(store: s, rules: r, scheme: x, adapter: a)"]).isEmpty)
        #expect(Self.misuses(in: ["A.swift": TicketsScreenGuardTests.code("// PageSession(rules: r, files: f, scheme: x)")]).isEmpty)
    }

    @Test("the scan sees a missing setting and a forbidden call, and not a line in a comment")
    func scanSees() {
        #expect(Self.missing(in: [:]).count == Self.required.count)
        #expect(Self.present(in: ["A.swift": "let s = WKWebsiteDataStore.default()"]) == ["A.swift: WKWebsiteDataStore.default() (a page's store is never the default one)"])
        #expect(Self.present(in: ["A.swift": TicketsScreenGuardTests.code("// WKWebsiteDataStore.default()")]).isEmpty)
        #expect(Self.present(in: ["A.swift": "let ok = await self.view?.evaluate()"]).count == 1)
        let windowRefusal = "func webView(_ v: WKWebView, createWebViewWith c: WKWebViewConfiguration) -> WKWebView? { nil }"
        #expect(Self.present(in: ["PageDelegate.swift": windowRefusal]).isEmpty)
        #expect(Self.present(in: ["PageSession.swift": windowRefusal]) == ["PageSession.swift: createWebViewWith (no window opens for a page)"])
    }
}
