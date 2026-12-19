#if canImport(SwiftUI) && canImport(WebKit) && os(macOS)
import AgencyModel
import Foundation
import Network
import Testing
import WebKit
@testable import AgencyUI

/// A mock's page, run against a server on this machine that counts every connection made to it (agency#1644, "Mocks" in `docs/protocol.md`): a page that holds a link, a `meta` refresh, a
/// `link` preconnect and prefetch and stylesheet, a form, an external image, a frame, a script, and an SVG that sets an `href`, all pointing at the server, is taken through the
/// take-out and drawn in the app's web view, and the test fails when the server sees any connection (a preconnect makes no request, so connections are counted, not requests), when
/// the page's script ran, when a navigation got past the first load, or when a `data:` image did not draw. A control that draws the same page in a plain web view must reach the server,
/// or a count of nothing would mean nothing.
@MainActor
@Suite("A mock's page fetches nothing and goes nowhere", .serialized)
struct MockSandboxWebTests {
    /// A server on `127.0.0.1` that counts connections.
    private final class Loopback: @unchecked Sendable {
        private let listener: NWListener
        private let lock = NSLock()
        private var count = 0
        private(set) var port: UInt16 = 0

        init() async throws {
            let parameters = NWParameters.tcp
            parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: "127.0.0.1", port: .any)
            listener = try NWListener(using: parameters)
            listener.newConnectionHandler = { [weak self] connection in
                self?.lock.withLock { self?.count += 1 }
                connection.start(queue: .global())
                connection.send(content: Data("HTTP/1.1 200 OK\r\nContent-Length: 1\r\nConnection: close\r\n\r\nx".utf8), completion: .contentProcessed { _ in connection.cancel() })
            }
            port = try await withCheckedThrowingContinuation { (next: CheckedContinuation<UInt16, Error>) in
                let once = OnceBox()
                listener.stateUpdateHandler = { [listener] state in
                    switch state {
                    case .ready where once.take(): next.resume(returning: listener.port?.rawValue ?? 0)
                    case .failed(let error) where once.take(): next.resume(throwing: error)
                    default: break
                    }
                }
                listener.start(queue: .global())
            }
        }

        var connections: Int { lock.withLock { count } }
        func stop() { listener.cancel() }
        var base: String { "http://127.0.0.1:\(port)" }
    }

    private final class OnceBox: @unchecked Sendable {
        private let lock = NSLock()
        private var done = false
        func take() -> Bool { lock.withLock { if done { return false } else { done = true; return true } } }
    }

    /// A 2 by 2 image, as a `data:` URI.
    private static let dataImage = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAYAAABytg0kAAAAEUlEQVR4nGP4z8DwH4QZYAwAR8oH+WdZbrcAAAAASUVORK5CYII="

    private static func page(_ base: String) -> String {
        """
        <!doctype html>
        <html><head><title>kept</title>
        <link rel="stylesheet" href="\(base)/style.css">
        <link rel="preconnect" href="\(base)">
        <link rel="prefetch" href="\(base)/prefetch">
        <link rel="dns-prefetch" href="\(base)">
        <meta http-equiv="refresh" content="0; url=\(base)/refresh">
        <style>body { font: 14px sans-serif }</style>
        <script src="\(base)/script.js"></script>
        <script>document.title = 'ran';</script>
        </head><body>
        <a id="link" href="\(base)/link">a link</a>
        <a href="\(base)/blank" target="_blank">blank</a>
        <form action="\(base)/form" method="post"><button id="send">send</button></form>
        <img id="external" src="\(base)/image.png" width="8" height="8">
        <img id="inline" src="\(dataImage)" width="8" height="8">
        <iframe src="\(base)/frame"></iframe>
        <svg width="50" height="20"><a href="\(base)/svg"><rect width="50" height="20"/></a>
          <set attributeName="href" to="\(base)/set"/><animate attributeName="href" values="\(base)/animate"/></svg>
        </body></html>
        """
    }

    /// Waits for a web view's load to finish, and records the navigations it is asked to make.
    private final class Observer: NSObject, WKNavigationDelegate {
        private(set) var navigations = 0
        private(set) var cancelled = 0
        private var continuation: CheckedContinuation<Void, Never>?
        private var isDone = false

        func loaded() async {
            await withCheckedContinuation { (next: CheckedContinuation<Void, Never>) in
                if isDone { next.resume() } else { continuation = next }
            }
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { isDone = true; continuation?.resume(); continuation = nil }
        func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { isDone = true; continuation?.resume(); continuation = nil }
        func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { isDone = true; continuation?.resume(); continuation = nil }

        func webView(_ webView: WKWebView, decidePolicyFor navigationAction: WKNavigationAction, decisionHandler: @escaping @MainActor (WKNavigationActionPolicy) -> Void) {
            navigations += 1
            if navigations > 1 { cancelled += 1; decisionHandler(.cancel) } else { decisionHandler(.allow) }
        }
    }

    private func settle() async { try? await Task.sleep(for: .seconds(2)) }

    private func read(_ view: WKWebView, _ script: String) async -> Any? { try? await view.evaluateJavaScript(script) }

    private func takenOut(_ page: String, rules: WKContentRuleList) async -> String? {
        let runner = MockTakeOutRunner(rules: rules)
        return await MockTakeOut.run(page, timeout: MockWait.takeOut) { try await runner.pass($0) }
    }

    @Test("a take-out view whose web process ended is made ready again, and takes the next page through")
    func survivesTheEndOfItsWebProcess() async throws {
        let rules = try #require(await MockWebViews.ruleList())
        let runner = MockTakeOutRunner(rules: rules)
        let first = try await runner.pass("<p>one</p>")
        #expect(first.contains("<p>one</p>"))
        let kill = NSSelectorFromString("_killWebContentProcess")
        try #require(runner.view.responds(to: kill), "this WebKit has no way to end a web process")
        _ = runner.view.perform(kill)
        for _ in 0..<100 where runner.view.url != nil { try await Task.sleep(for: .milliseconds(100)) }
        let second = try await runner.pass("<p>two</p>")
        #expect(second.contains("<p>two</p>"), "the page taken through after the process ended: \(second)")
    }

    @Test("the control: the same page in a plain web view reaches the server, so that a count of none means something")
    func control() async throws {
        let server = try await Loopback()
        defer { server.stop() }
        let view = WKWebView(frame: .zero, configuration: WKWebViewConfiguration())
        let observer = Observer()
        view.navigationDelegate = observer
        view.loadHTMLString(Self.page(server.base), baseURL: nil)
        await observer.loaded()
        await settle()
        #expect(server.connections >= 1, "the page is made to reach the server: \(server.connections)")
    }

    @Test("the page as it came, in the app's web view and with no take-out, fetches nothing, runs no script and goes nowhere")
    func rulesAloneHold() async throws {
        let rules = try #require(await MockWebViews.ruleList())
        let server = try await Loopback()
        defer { server.stop() }
        let view = MockWebViews.pageView(rules: rules)
        let observer = Observer()
        view.navigationDelegate = observer
        view.loadHTMLString(Self.page(server.base), baseURL: nil)
        await observer.loaded()
        await settle()
        #expect(server.connections == 0, "the server saw \(server.connections) connections")
        #expect(await read(view, "document.title") as? String == "kept", "the page's own script did not run")
        #expect(await read(view, "document.getElementById('inline').naturalWidth") as? Int == 2, "a data: image is drawn")
        #expect(await read(view, "document.getElementById('external').naturalWidth") as? Int == 0, "an external image is not")
        // The page's own `meta` refresh and frame ask to navigate too, and are cancelled; a navigation of a script's, asked for after them, is one more.
        let before = observer.cancelled
        _ = await read(view, "location.href = '\(server.base)/script-navigation'")
        await settle()
        #expect(observer.cancelled > before && server.connections == 0, "a navigation after the first load is cancelled, and nothing reaches the server: \(before) to \(observer.cancelled), \(server.connections)")
        // What this does not hold, and why the take-out is not optional: pressing a link of the page as it came makes WebKit open a connection to the link's host (a preconnect, before
        // the navigation is asked about), though the navigation is cancelled. A page with no link in it has nothing to press (`takenOutPageFetchesNothing`).
    }

    @Test("the page after the take-out has none of what loads, navigates, submits or animates a link, and the policy comes first")
    func takeOutResult() async throws {
        let rules = try #require(await MockWebViews.ruleList())
        let cleaned = try #require(await takenOut(Self.page("http://127.0.0.1:9"), rules: rules))
        #expect(cleaned.hasPrefix("<!DOCTYPE html><html><head><meta http-equiv=\"Content-Security-Policy\" content=\"\(MockSandbox.policy)\"><meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">"))
        for gone in ["href=", "action=", "<script", "<link", "<iframe", "<form", "<set", "<animate", "http-equiv=\"refresh\"", "formaction", "ping="] {
            #expect(!cleaned.contains(gone), "the take-out left \(gone)")
        }
        #expect(cleaned.contains("data:image/png;base64,") && cleaned.contains("<style>") && cleaned.contains("a link"), "and left what is the page's own")
        #expect(cleaned.components(separatedBy: "Content-Security-Policy").count == 2, "one policy, the app's")
    }

    @Test("the take-out leaves a page that is taken through it as it is, and takes out what hides in markup that reads differently")
    func fixedPointAndCorpus() async throws {
        let rules = try #require(await MockWebViews.ruleList())
        let runner = MockTakeOutRunner(rules: rules)
        let pages = [
            #"<svg><a xlink:href="http://x/1"><text>t</text></a><use href="http://x/2"/><image href="http://x/3"/></svg>"#,
            #"<svg><set attributeName="href" to="http://x/4" begin="click"/><animate attributeName="href" values="http://x/5"/><animateMotion/><animateTransform/><discard/></svg>"#,
            #"<template><a href="http://x/6">t</a><script>1</script><svg><set attributeName="href" to="http://x/7"/></svg></template><p>p</p>"#,
            #"<math><mi xlink:href="http://x/8">x</mi></math><noscript><a href="http://x/9">n</a></noscript>"#,
            #"<table><form action="http://x/10"><input formaction="http://x/11"></form></table><a ping="http://x/12" href="http://x/13">a</a>"#,
            #"<base href="http://x/14"><object data="http://x/15"></object><embed src="http://x/16"><frame src="http://x/17"><meta http-equiv="refresh" content="0;url=http://x/18">"#,
            #"<SVG><SET attributeName="href" to="http://x/19"/><ANIMATE ATTRIBUTENAME="href"/></SVG>"#,
            #"<div action="http://x/20">a</div><button formaction="http://x/21" ping="http://x/22">b</button>"#,
        ]
        for page in pages {
            let first = try #require(await MockTakeOut.run(page, timeout: MockWait.takeOut) { try await runner.pass($0) }, "a page was not taken out: \(page)")
            let again = try await runner.pass(first)
            #expect(again == first, "a page taken through again is the same: \(page)")
            for gone in ["href=", "xlink:href", "<set", "<animate", "<discard", "<form", "<base", "<object", "<embed", "<frame", "action=", "formaction", "ping=", "refresh", "http://x/"] {
                #expect(!first.lowercased().contains(gone.lowercased()), "\(gone) is left in \(page)")
            }
        }
    }

    @Test("the page after the take-out, in the app's web view, fetches nothing and draws its own images")
    func takenOutPageFetchesNothing() async throws {
        let rules = try #require(await MockWebViews.ruleList())
        let server = try await Loopback()
        defer { server.stop() }
        let cleaned = try #require(await takenOut(Self.page(server.base), rules: rules))
        let view = MockWebViews.pageView(rules: rules)
        let observer = Observer()
        view.navigationDelegate = observer
        view.loadHTMLString(cleaned, baseURL: nil)
        await observer.loaded()
        await settle()
        #expect(server.connections == 0, "the server saw \(server.connections) connections")
        #expect(await read(view, "document.getElementById('inline').naturalWidth") as? Int == 2)
        #expect(await read(view, "document.querySelectorAll('[href]').length") as? Int == 0, "no link is left to press, drag or preview")
        #expect(observer.navigations == 1, "only the first load")
        // Everything in the page is pressed, and a form (none is left) would be sent: nothing reaches the server and nothing is navigated.
        _ = await read(view, "document.querySelectorAll('*').forEach((element) => element.click()); document.querySelectorAll('form').forEach((form) => form.submit());")
        await settle()
        #expect(server.connections == 0 && observer.navigations == 1, "pressing everything goes nowhere: \(server.connections), \(observer.navigations)")
    }
}
#endif
