#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation
import Network
import Testing
import WebKit
@testable import AgencyUI

/// The proxy hole of a page's data store (agency#4111): the app's own listener on a free loopback port, which closes every connection at once, given to the page's store with no failover, held for the page's
/// life and let go with it.
@MainActor
@Suite("A page's data store sends everything to a port the app holds, which closes at once")
struct PageProxyTests {
    /// What came of a connection to the port: `reached` when it was made, and `ended` when it was closed from the other side (an end or a reset) within the time given.
    private struct Outcome {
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

    private func outcome(of connection: NWConnection, within seconds: Int) async -> Outcome {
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

    private func connection(to hole: PageProxyHole) -> NWConnection {
        NWConnection(host: NWEndpoint.Host("127.0.0.1"), port: hole.port, using: .tcp)
    }

    @Test("the hole listens on a port of the loopback address, and a connection to it ends at once")
    func closesAtOnce() async throws {
        let hole = try #require(await PageProxyHole.open())
        #expect(hole.port.rawValue > 0)
        let result = await outcome(of: connection(to: hole), within: 30)
        #expect(result.reached && result.ended, "the connection was made and ended from the other side: reached \(result.reached), ended \(result.ended)")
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

    @Test("a session's view has a store with the proxy, and ending the page lets the port go")
    func theSessionCarriesIt() async throws {
        let hole = try #require(await PageProxyHole.open())
        let session = try #require(PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: hole))
        let proxies = try #require(session.view).configuration.websiteDataStore.proxyConfigurations
        #expect(proxies.count == 1 && proxies.first?.allowFailover == false, "the view's store: \(proxies.count) proxies")
        let before = await outcome(of: connection(to: hole), within: 30)
        #expect(before.reached && before.ended, "while the page lives the port answers and closes: reached \(before.reached), ended \(before.ended)")
        session.end()
        try await Task.sleep(for: .milliseconds(500))
        let after = await outcome(of: connection(to: hole), within: 5)
        #expect(!after.reached, "after the page ends the port is let go: reached \(after.reached)")
    }
}
#endif
