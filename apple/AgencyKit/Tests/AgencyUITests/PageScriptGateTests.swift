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
    @Test("scripts are allowed when all four stand, and in none of the other fifteen cases")
    func allFourOrNone() {
        let both = [true, false]
        var allowed = 0
        for rules in both {
            for proxy in both {
                for files in both {
                    for system in both {
                        let gate = PageScriptGate(rulesAreCompiled: rules, proxyIsSet: proxy, relayFilesArePresent: files, systemIsAtFloor: system)
                        let everything = rules && proxy && files && system
                        #expect(gate.allowsScripts == everything, "rules \(rules), proxy \(proxy), files \(files), system \(system)")
                        if gate.allowsScripts { allowed += 1 }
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

    @Test("a store has the proxy only when it has the one proxy with no failover")
    func theProxyIsReadBack() async throws {
        let hole = try #require(await PageProxyHole.open())
        let without = WKWebsiteDataStore.nonPersistent()
        #expect(!PageSession.hasTheHoleProxy(without), "a store without a proxy")
        let with = WKWebsiteDataStore.nonPersistent()
        hole.apply(to: with)
        #expect(PageSession.hasTheHoleProxy(with), "a store with the hole's proxy")
        let failover = WKWebsiteDataStore.nonPersistent()
        var proxy = ProxyConfiguration(socksv5Proxy: NWEndpoint.hostPort(host: NWEndpoint.Host("127.0.0.1"), port: hole.port))
        proxy.allowFailover = true
        failover.proxyConfigurations = [proxy]
        #expect(!PageSession.hasTheHoleProxy(failover), "a store whose proxy fails over to the network direct")
        let two = WKWebsiteDataStore.nonPersistent()
        var again = proxy
        again.allowFailover = false
        two.proxyConfigurations = [again, again]
        #expect(!PageSession.hasTheHoleProxy(two), "a store with two proxies")
        hole.close()
    }

    @Test("a session is made when all four stand, and has no view when the list, the files or the proxy is missing")
    func theSessionFollowsTheGate() async throws {
        let rules = await PageRuleStore.list()
        let hole = try #require(await PageProxyHole.open())
        #expect(PageSession(rules: rules, files: PageRelayCases.files, proxy: hole) != nil)
        #expect(PageSession(rules: nil, files: PageRelayCases.files, proxy: hole) == nil)
        #expect(PageSession(rules: rules, files: nil, proxy: hole) == nil)
        #expect(PageSession(rules: rules, files: PageRelayCases.files, proxy: nil) == nil)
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
#endif
