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

    private static let folder = "AgencyKit/Sources/AgencyUI/Page"

    private static func sources() -> [String: String] {
        let url = root().appendingPathComponent(folder)
        let files = (try? FileManager.default.contentsOfDirectory(at: url, includingPropertiesForKeys: nil)) ?? []
        return Dictionary(files.filter { $0.pathExtension == "swift" }.map { ($0.lastPathComponent, TicketsScreenGuardTests.code((try? String(contentsOf: $0, encoding: .utf8)) ?? "")) }, uniquingKeysWith: { first, _ in first })
    }

    static let required: [(code: String, why: String)] = [
        ("guard let rules, let files else { return nil }", "no content blocker list or no relay files, no view"),
        ("configuration.websiteDataStore = store", "the view uses that store"),
        ("configuration.defaultWebpagePreferences.allowsContentJavaScript = true", "the relay's own script runs; what the page's scripts may do is the relay's frame and the blocker's"),
        ("configuration.preferences.javaScriptCanOpenWindowsAutomatically = false", "nothing opens a window"),
        ("configuration.preferences.isElementFullscreenEnabled = false", "no element goes full screen"),
        ("configuration.userContentController.add(rules)", "the content blocker is on the view"),
        ("configuration.setURLSchemeHandler(scheme, forURLScheme: PageRelayFiles.scheme)", "the relay is served by the handler the view is given"),
        ("configuration: configuration(store: store, rules: rules, scheme: scheme)", "the view is made from a configuration that has the list, before the view exists"),
        ("scheme ?? PageRelayScheme(files: files)", "the view's handler is the app's handler of two files unless a test gives another"),
        ("makeView(store: WKWebsiteDataStore.nonPersistent(), rules: rules,", "the store is made for the view and held by its configuration alone, so it goes with the view"),
        ("configuration.dataDetectorTypes = []", "no phone number, address or date is made a link (iOS)"),
        ("configuration.allowsInlineMediaPlayback = true", "a video plays inside the page, not in the system's full-screen player over the app (iOS)"),
        ("configuration.mediaTypesRequiringUserActionForPlayback = .all", "no media plays without the owner's tap (iOS)"),
        ("configuration.allowsAirPlayForMediaPlayback = false", "no AirPlay (iOS)"),
        ("configuration.allowsPictureInPictureMediaPlayback = false", "no picture in picture (iOS)"),
        ("view.allowsLinkPreview = false", "no preview (force-click and long-press)"),
        ("view.allowsBackForwardNavigationGestures = false", "no swipe back out of the page (iOS)"),
        ("view.stopLoading()", "ending a page stops its loading"),
        ("view.navigationDelegate = nil", "and lets go of its delegates"),
        ("view.uiDelegate = nil", "and lets go of its delegates"),
        ("view.configuration.userContentController.removeAllScriptMessageHandlers()", "and of its message handlers"),
        ("view.configuration.userContentController.removeAllUserScripts()", "and of its scripts"),
        ("self.view = nil", "and drops the view itself"),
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
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files["PageSession.swift"] ?? "").contains($0.code) }.map { "PageSession.swift: \($0.code) (\($0.why))" }
    }

    static func present(in files: [String: String]) -> [String] {
        files.keys.sorted().flatMap { name in forbidden.filter { (files[name] ?? "").contains($0.code) }.map { "\(name): \($0.code) (\($0.why))" } }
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
    }

    @Test("the scan sees a missing setting and a forbidden call, and not a line in a comment")
    func scanSees() {
        #expect(Self.missing(in: [:]).count == Self.required.count)
        #expect(Self.present(in: ["A.swift": "let s = WKWebsiteDataStore.default()"]) == ["A.swift: WKWebsiteDataStore.default() (a page's store is never the default one)"])
        #expect(Self.present(in: ["A.swift": TicketsScreenGuardTests.code("// WKWebsiteDataStore.default()")]).isEmpty)
    }
}
