#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation
import Network
import Testing
import WebKit
@testable import AgencyUI

/// The switch that lets a page run its scripts (agency#4111): all four things the walls stand on, or no session.
@MainActor
@Suite("A page runs its scripts only when the list, the proxy, the relay's files and the system are all there")
struct PageScriptGateTests {
    @Test("scripts are allowed when all five stand, and in none of the other thirty-one cases")
    func allFiveOrNone() {
        let both = [true, false]
        var allowed = 0
        for rules in both {
            for proxy in both {
                for listening in both {
                    for files in both {
                        for system in both {
                            let gate = PageScriptGate(rulesAreCompiled: rules, proxyIsSet: proxy, holeIsListening: listening, relayFilesArePresent: files, systemIsAtFloor: system)
                            let everything = rules && proxy && listening && files && system
                            #expect(gate.allowsScripts == everything, "rules \(rules), proxy \(proxy), listening \(listening), files \(files), system \(system)")
                            if gate.allowsScripts { allowed += 1 }
                        }
                    }
                }
            }
        }
        #expect(allowed == 1)
    }

    @Test("the floor is the one of the package, and the system the tests run on is at it")
    func theFloor() {
        #if os(iOS)
        #expect(PageScriptGate.floor.majorVersion == 17 && PageScriptGate.floor.minorVersion == 4)
        #else
        #expect(PageScriptGate.floor.majorVersion == 14 && PageScriptGate.floor.minorVersion == 0)
        #endif
        #expect(PageScriptGate.runningSystemIsAtFloor)
    }

    @Test("a store has the proxy only when it has the one proxy, at the hole's address, with no failover")
    func theProxyIsReadBack() async throws {
        let hole = try #require(await PageProxyHole.open())
        let other = try #require(await PageProxyHole.open())
        let without = WKWebsiteDataStore.nonPersistent()
        #expect(!PageSession.hasTheHoleProxy(without, of: hole), "a store without a proxy")
        let with = WKWebsiteDataStore.nonPersistent()
        hole.apply(to: with)
        #expect(PageSession.hasTheHoleProxy(with, of: hole), "a store with the hole's proxy")
        #expect(!PageSession.hasTheHoleProxy(with, of: other), "a store whose proxy is at another port than the hole's")
        #expect(!PageSession.hasTheHoleProxy(with, of: nil), "no hole")
        let failover = WKWebsiteDataStore.nonPersistent()
        var proxy = ProxyConfiguration(socksv5Proxy: NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: hole.port))
        proxy.allowFailover = true
        failover.proxyConfigurations = [proxy]
        #expect(!PageSession.hasTheHoleProxy(failover, of: hole), "a store whose proxy fails over to the network direct")
        let two = WKWebsiteDataStore.nonPersistent()
        var again = proxy
        again.allowFailover = false
        two.proxyConfigurations = [again, again]
        #expect(!PageSession.hasTheHoleProxy(two, of: hole), "a store with two proxies")
        hole.close()
        other.close()
    }

    @Test("a session is made when all five stand, and has no view when the list, the files or the proxy is missing")
    func theSessionFollowsTheGate() async throws {
        let rules = await PageRuleStore.list()
        let hole = try #require(await PageProxyHole.open())
        #expect(PageSession(rules: rules, files: PageRelayCases.files, proxy: hole) != nil)
        #expect(PageSession(rules: nil, files: PageRelayCases.files, proxy: hole) == nil)
        #expect(PageSession(rules: rules, files: nil, proxy: hole) == nil)
        #expect(PageSession(rules: rules, files: PageRelayCases.files, proxy: nil) == nil)
        hole.close()
    }

    @Test("a hole that was lost before the session was made gives no session, and one that is lost before it is watched tells at once")
    func aHoleLostEarlyIsRefused() async throws {
        let rules = await PageRuleStore.list()
        let hole = try #require(await PageProxyHole.open())
        hole.handle(.failed(.posix(.ECONNABORTED)))
        #expect(!hole.isListening, "the hole knows it was lost")
        #expect(PageSession(rules: rules, files: PageRelayCases.files, proxy: hole) == nil, "the gate refuses a hole the app no longer holds")
        let told = Tally()
        hole.watch { told.add() }
        #expect(told.value == 1, "a loss that came before the watch is told when the watch is set")
        let closed = try #require(await PageProxyHole.open())
        closed.close()
        #expect(!closed.isListening)
        #expect(PageSession(rules: rules, files: PageRelayCases.files, proxy: closed) == nil, "a hole that was closed is refused too")
        hole.close()
    }

    @Test("a listener that fails after it was ready ends the page, and its other states do not")
    func aLostListenerEndsThePage() async throws {
        let hole = try #require(await PageProxyHole.open())
        let session = try #require(PageSession(rules: await PageRuleStore.list(), files: PageRelayCases.files, proxy: hole))
        hole.handle(.ready)
        hole.handle(.cancelled)
        hole.handle(.setup)
        hole.handle(.waiting(.posix(.ENETDOWN)))
        try await Task.sleep(for: .milliseconds(500))
        #expect(session.view != nil, "no state but a failure ends the page")
        hole.handle(.failed(.posix(.ECONNABORTED)))
        for _ in 0..<100 where session.view != nil { try await Task.sleep(for: .milliseconds(100)) }
        #expect(session.view == nil, "the listener failed, so the page ended")
        hole.close()
    }
}

/// A count that several queues add to.
private final class Tally: @unchecked Sendable {
    private let lock = NSLock()
    private var count = 0

    func add() { lock.withLock { count += 1 } }
    var value: Int { lock.withLock { count } }
}
#endif
