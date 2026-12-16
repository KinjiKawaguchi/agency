#if canImport(WebKit) && canImport(SwiftUI)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// A page's web view, made by `PageSession` (agency#4111): its settings, a store of its own for each page, nothing without the list and the relay's files, and everything let go when the page ends, with
/// many pages in one process. The source of the settings is also read on Linux (`PageSessionGuardTests`).
@MainActor
@Suite("A page's session is its own web view and store, and lets go of both")
struct PageSessionTests {
    final class Weak<T: AnyObject> {
        weak var value: T?
        init(_ value: T) { self.value = value }
    }

    private func session() async -> PageSession? {
        PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: await PageProxyHole.open())
    }

    @Test("the view has the settings, and a store that is new, not the default and keeps nothing")
    func settings() async throws {
        let session = try #require(await session())
        let view = try #require(session.view)
        let store = view.configuration.websiteDataStore
        #expect(!store.isPersistent && store !== WKWebsiteDataStore.default())
        #expect(view.configuration.defaultWebpagePreferences.allowsContentJavaScript)
        #expect(!view.configuration.preferences.javaScriptCanOpenWindowsAutomatically)
        #expect(!view.configuration.preferences.isElementFullscreenEnabled)
        #expect(view.configuration.urlSchemeHandler(forURLScheme: PageRelayFiles.scheme) is PageRelayScheme)
        #expect(!view.allowsLinkPreview)
        #expect(view.navigationDelegate is PageDelegate && view.uiDelegate is PageDelegate)
        #if os(iOS)
        #expect(view.configuration.dataDetectorTypes.isEmpty && view.configuration.allowsInlineMediaPlayback && !view.configuration.allowsAirPlayForMediaPlayback)
        #expect(!view.configuration.allowsPictureInPictureMediaPlayback && view.configuration.mediaTypesRequiringUserActionForPlayback == .all)
        #endif
        session.end()
    }

    @Test("each page has a store of its own")
    func storeOfItsOwn() async throws {
        let first = try #require(await session())
        let second = try #require(await session())
        #expect(first.view?.configuration.websiteDataStore !== second.view?.configuration.websiteDataStore)
        first.end()
        second.end()
    }

    /// Takes every address a view asks of the relay's scheme and finishes it with nothing, to count what reaches the handler.
    final class CountingScheme: NSObject, WKURLSchemeHandler {
        private(set) var addresses: [String] = []

        @MainActor
        func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
            addresses.append(task.request.url?.absoluteString ?? "")
            if let url = task.request.url, let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: nil) {
                task.didReceive(response)
                task.didReceive(Data())
            }
            task.didFinish()
        }

        func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}
    }

    @Test("a view made by the session's own function carries the list: an address it blocks never reaches the handler, and the relay's page does")
    func configurationCarriesTheList() async throws {
        let scheme = CountingScheme()
        let configuration = PageSession.configuration(store: WKWebsiteDataStore.nonPersistent(), rules: try #require(await PageRuleStore.list()), scheme: scheme, adapter: PageAdapter(onWord: { _ in }))
        let view = WKWebView(frame: .zero, configuration: configuration)
        // The control first: the relay's page reaches the handler, which shows the view runs and that the handler is asked. In a simulator under load the first load takes a minute.
        view.load(URLRequest(url: try #require(URL(string: PageRelayFiles.pageAddress))))
        for _ in 0..<900 where scheme.addresses.isEmpty { try await Task.sleep(for: .milliseconds(100)) }
        #expect(scheme.addresses == [PageRelayFiles.pageAddress], "the control reached the handler: \(scheme.addresses)")
        view.load(URLRequest(url: try #require(URL(string: "agency-page://relay/frame/other.js"))))
        try await Task.sleep(for: .seconds(3))
        #expect(scheme.addresses == [PageRelayFiles.pageAddress], "reached the handler: \(scheme.addresses)")
        view.stopLoading()
    }

    /// Serves a page that asks, every 10 ms, for an address the list allows and for one it blocks, and counts what reaches it.
    final class AskingScheme: NSObject, WKURLSchemeHandler {
        static let page = "<!doctype html><script>setInterval(function () { new Image().src = 'agency-page://relay/frame/page.js'; new Image().src = 'agency-page://relay/frame/blocked.png?' + Date.now() }, 10)</script>"
        private(set) var allowed = 0
        private(set) var blocked: [String] = []

        @MainActor
        func webView(_ webView: WKWebView, start task: any WKURLSchemeTask) {
            guard let url = task.request.url else { return task.didFinish() }
            let address = url.absoluteString
            let isPage = address == PageRelayFiles.pageAddress
            if address == PageRelayFiles.pageAddress.replacingOccurrences(of: "page.html", with: "page.js") { allowed += 1 } else if !isPage { blocked.append(address) }
            let headers = ["Content-Type": isPage ? "text/html; charset=utf-8" : "image/png", "Cache-Control": "no-store"]
            if let response = HTTPURLResponse(url: url, statusCode: 200, httpVersion: "HTTP/1.1", headerFields: headers) { task.didReceive(response) }
            task.didReceive(isPage ? Data(Self.page.utf8) : Data())
            task.didFinish()
        }

        func webView(_ webView: WKWebView, stop task: any WKURLSchemeTask) {}
    }

    @Test("a page that keeps asking for a blocked address is held by the list while it ends: nothing it asks for reaches the handler")
    func listHoldsWhileThePageEnds() async throws {
        let scheme = AskingScheme()
        let session = try #require(PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: await PageProxyHole.open(), scheme: scheme))
        let request = URLRequest(url: try #require(URL(string: PageRelayFiles.pageAddress)))
        PageHostWindow.show(session.view)
        session.view?.load(request)
        // The page is shown to run before anything is read from the handler: on a loaded runner its first ask takes seconds, in a simulator under load a minute.
        for _ in 0..<900 where scheme.allowed == 0 { try await Task.sleep(for: .milliseconds(100)) }
        try await Task.sleep(for: .seconds(1))
        #expect(scheme.allowed > 0, "the page runs and asks: \(scheme.allowed) asks of an allowed address")
        #expect(scheme.blocked.isEmpty, "before the end: \(scheme.blocked.count) asks of a blocked address reached the handler")
        PageHostWindow.hide(session.view)
        session.end()
        try await Task.sleep(for: .seconds(2))
        #expect(scheme.blocked.isEmpty, "after the end: \(scheme.blocked.count) asks of a blocked address reached the handler")
    }

    @Test("without the list or the relay's files there is no view")
    func noViewWithoutTheWalls() async {
        let hole = await PageProxyHole.open()
        #expect(PageSession(rules: nil, files: PageRelayCases.files, proxy: hole) == nil)
        #expect(PageSession(rules: await PageRuleStore.list(), files: nil, proxy: hole) == nil)
        #expect(PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: nil) == nil)
        #expect(PageSession(rules: nil, files: nil, proxy: nil) == nil)
    }

    @Test("ending a page lets go of its view and its store")
    func endLetsGo() async throws {
        let session = try #require(await session())
        // Only weak references are kept: a view held by this function would outlive the session's end.
        let held = try #require(session.view.map { (Weak($0), Weak($0.configuration.websiteDataStore)) })
        session.end()
        #expect(session.view == nil)
        for _ in 0..<50 where held.0.value != nil || held.1.value != nil { try await Task.sleep(for: .milliseconds(100)) }
        #expect(held.0.value == nil && held.1.value == nil)
    }

    @Test("many pages in one process leave nothing behind: every view and store is gone, and the web processes are back to where they were")
    func manyPages() async throws {
        let before = Self.processes()
        var held: [(Weak<WKWebView>, Weak<WKWebsiteDataStore>)] = []
        for _ in 0..<25 {
            let session = try #require(await session())
            let view = try #require(session.view)
            held.append((Weak(view), Weak(view.configuration.websiteDataStore)))
            view.load(URLRequest(url: try #require(URL(string: PageRelayFiles.pageAddress))))
            for _ in 0..<50 where view.isLoading || view.url == nil { try await Task.sleep(for: .milliseconds(100)) }
            session.end()
        }
        try await Task.sleep(for: .seconds(5))
        #expect(held.allSatisfy { $0.0.value == nil && $0.1.value == nil }, "views left: \(held.filter { $0.0.value != nil }.count), stores left: \(held.filter { $0.1.value != nil }.count)")
        if let before, let after = Self.processes() { #expect(after.content <= before.content + 2 && after.network <= before.network + 2, "web processes: \(before) then \(after)") }
    }

    /// The web content and network processes of this machine, read from the process list (macOS; `nil` where it cannot be read).
    private static func processes() -> (content: Int, network: Int)? {
        #if os(macOS)
        let task = Process()
        task.executableURL = URL(fileURLWithPath: "/bin/ps")
        task.arguments = ["-axo", "command="]
        let pipe = Pipe()
        task.standardOutput = pipe
        guard (try? task.run()) != nil else { return nil }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        task.waitUntilExit()
        let lines = String(decoding: data, as: UTF8.self).split(separator: "\n")
        return (lines.filter { $0.contains("WebKit.WebContent") }.count, lines.filter { $0.contains("WebKit.Networking") }.count)
        #else
        return nil
        #endif
    }
}
#endif
