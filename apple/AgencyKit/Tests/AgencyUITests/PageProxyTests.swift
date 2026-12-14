#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation
import Network
import Testing
import WebKit
@testable import AgencyUI

/// The proxy hole of a page's data store (agency#4111): the app's own listener on a free loopback port, which closes every connection at once, given to the page's store with no failover, held by the
/// page's view and let go with it.
@MainActor
@Suite("A page's data store sends everything to a port the app holds, which closes at once")
struct PageProxyTests {
    @Test("the hole listens on a port of the loopback address, and a connection to it ends at once")
    func closesAtOnce() async throws {
        let hole = try #require(await PageProxyHole.open())
        #expect(hole.port.rawValue > 0)
        let result = await Probe.connect(to: hole.port, within: 30)
        #expect(result.reached && result.ended, "the connection was made and ended from the other side: reached \(result.reached), ended \(result.ended)")
        #expect(hole.connections == 1, "the hole counted the connection: \(hole.connections)")
        hole.close()
    }

    @Test("two holes are two ports")
    func twoPorts() async throws {
        let first = try #require(await PageProxyHole.open())
        let second = try #require(await PageProxyHole.open())
        #expect(first.port != second.port)
        first.close()
        second.close()
    }

    @Test("a store given the hole has its proxy, on the hole's port, with no failover")
    func theStoreHasTheProxy() async throws {
        let hole = try #require(await PageProxyHole.open())
        let store = WKWebsiteDataStore.nonPersistent()
        #expect(store.proxyConfigurations.isEmpty, "a store has no proxy before")
        hole.apply(to: store)
        let proxies = store.proxyConfigurations
        #expect(proxies.count == 1, "one proxy: \(proxies.count)")
        #expect(proxies.first?.allowFailover == false, "no failover")
        hole.close()
    }

    @Test("a session's view has a store with the proxy, and the port is let go after the page ends and its view is gone")
    func theSessionCarriesIt() async throws {
        let hole = try #require(await PageProxyHole.open())
        let session = try #require(PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: hole))
        let proxies = try #require(session.view).configuration.websiteDataStore.proxyConfigurations
        #expect(proxies.count == 1 && proxies.first?.allowFailover == false, "the view's store: \(proxies.count) proxies")
        let before = await Probe.connect(to: hole.port, within: 30)
        #expect(before.reached && before.ended, "while the page lives the port answers and closes: reached \(before.reached), ended \(before.ended)")
        let port = hole.port
        session.end()
        _ = consume hole
        #expect(await Probe.isGone(port, within: 30), "after the page ends and its view is gone the port is let go")
    }

    @Test("the port is held while the page's view lives, even after the session has ended")
    func theViewHoldsThePort() async throws {
        var held: [WKWebView] = []
        let port: NWEndpoint.Port
        do {
            let hole = try #require(await PageProxyHole.open())
            port = hole.port
            let session = try #require(PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: hole))
            held.append(try #require(session.view))
            session.end()
        }
        let whileHeld = await Probe.connect(to: port, within: 30)
        #expect(whileHeld.reached && whileHeld.ended, "the view lives, so the port answers: reached \(whileHeld.reached), ended \(whileHeld.ended)")
        held.removeAll()
        #expect(await Probe.isGone(port, within: 30), "the view is gone, so the port is let go")
    }

    @Test("a fetch of the page to a host name reaches the hole and never its destination")
    func aFetchStopsAtTheHole() async throws {
        let destination = try #require(await Destination.open())
        let url = "http://sink.localhost:\(destination.port)/x"
        let control = try await fetch(url, through: nil, destination: destination)
        #expect(control.destination > 0, "without the proxy the fetch reaches its destination, so the destination can be reached: \(control.destination)")
        let hole = try #require(await PageProxyHole.open())
        let result = try await fetch(url, through: hole, destination: destination)
        #expect(result.hole > 0, "the fetch reached the hole: \(result.hole)")
        #expect(result.destination == 0, "the fetch never reached its destination: \(result.destination)")
        hole.close()
        destination.close()
    }

    /// Fetches `url` from a page whose store has the hole's proxy (none when `hole` is `nil`), and counts what came to the hole and to the destination.
    private func fetch(_ url: String, through hole: PageProxyHole?, destination: Destination) async throws -> (hole: Int, destination: Int) {
        let store = WKWebsiteDataStore.nonPersistent()
        hole?.apply(to: store)
        let configuration = WKWebViewConfiguration()
        configuration.websiteDataStore = store
        let view = WKWebView(frame: CGRect(x: 0, y: 0, width: 300, height: 300), configuration: configuration)
        PageHostWindow.show(view)
        defer { PageHostWindow.hide(view) }
        view.loadHTMLString("<p>page</p>", baseURL: URL(string: url))
        let before = destination.connections
        let arrived = { hole != nil ? hole?.connections == 0 : destination.connections == before }
        // The page may not have loaded when the first fetch is asked for, and a machine under load takes long to start a web process: the fetch is asked again each second until it has arrived somewhere.
        for _ in 0..<90 where arrived() {
            _ = try? await view.callAsyncJavaScript("try { await fetch(url, {mode: 'no-cors'}); return 'ok' } catch (e) { return 'refused' }", arguments: ["url": url], in: nil, contentWorld: .page)
            try await Task.sleep(for: .seconds(1))
        }
        try await Task.sleep(for: .seconds(1))
        guard let hole else { return (0, destination.connections - before) }
        return (hole.connections, destination.connections - before)
    }
}

/// A count that several queues add to.
private final class Tally: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0

    func add() { lock.withLock { count += 1 } }
    var value: Int { lock.withLock { count } }
}

/// A listener on the loopback address that counts the connections that come to it: where a request would go if nothing stopped it.
private final class Destination: @unchecked Sendable {
    private let listener: NWListener
    private let tally: Tally
    let port: UInt16

    var connections: Int { tally.value }

    private init(listener: NWListener, tally: Tally, port: UInt16) {
        self.listener = listener
        self.tally = tally
        self.port = port
    }

    static func open() async -> Destination? {
        let parameters = NWParameters.tcp
        parameters.requiredLocalEndpoint = NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: .any)
        guard let listener = try? NWListener(using: parameters) else { return nil }
        let tally = Tally()
        listener.newConnectionHandler = { connection in
            tally.add()
            connection.cancel()
        }
        let once = Tally()
        let port: UInt16? = await withCheckedContinuation { next in
            listener.stateUpdateHandler = { [listener] state in
                switch state {
                case .ready where once.value == 0:
                    once.add()
                    next.resume(returning: listener.port?.rawValue)
                case .failed where once.value == 0:
                    once.add()
                    next.resume(returning: nil)
                default: break
                }
            }
            listener.start(queue: .global())
        }
        guard let port else { return nil }
        return Destination(listener: listener, tally: tally, port: port)
    }

    func close() { listener.cancel() }
}

/// A connection made to a port of the loopback address, and what came of it.
private enum Probe {
    struct Outcome {
        var reached = false
        var ended = false
    }

    private final class Box: @unchecked Sendable {
        private let lock = NSLock()
        private var outcome = Outcome()
        func reached() { lock.withLock { outcome.reached = true } }
        func ended() { lock.withLock { outcome.ended = true } }
        func failed() { lock.withLock { outcome.ended = false } }
        var value: Outcome { lock.withLock { outcome } }
    }

    /// What came of a connection to the port: `reached` when it was made, and `ended` when it was closed from the other side (an end or a reset) within the time given.
    static func connect(to port: NWEndpoint.Port, within seconds: Int) async -> Outcome {
        let connection = NWConnection(host: NWEndpoint.Host("127.0.0.1"), port: port, using: .tcp)
        let box = Box()
        connection.stateUpdateHandler = { state in
            switch state {
            case .ready:
                box.reached()
                connection.receive(minimumIncompleteLength: 1, maximumLength: 1) { _, _, isComplete, error in
                    if isComplete || error != nil { box.ended() }
                }
            case .failed, .waiting: box.failed()
            default: break
            }
        }
        connection.start(queue: .global())
        for _ in 0..<(seconds * 10) where !box.value.ended { try? await Task.sleep(for: .milliseconds(100)) }
        let result = box.value
        connection.cancel()
        return result
    }

    /// True once a connection to the port is no longer made, within the time given.
    static func isGone(_ port: NWEndpoint.Port, within seconds: Int) async -> Bool {
        for _ in 0..<(seconds * 2) {
            if await !connect(to: port, within: 2).reached { return true }
            try? await Task.sleep(for: .milliseconds(500))
        }
        return false
    }
}
#endif
