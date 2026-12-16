#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import AgencyAPI
import AgencyModel
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// The host of a request's page (agency#4111): it gives a page scripts only while the run's cap allows, says what the screen draws, tells the session whether the view is shown, and holds nothing of the
/// page once it is let go. The session here is a stand-in that says the relay's words when the test tells it to; the real one is read in `PageHangSessionTests`.
@MainActor
@Suite("A request's page gets scripts while the run's cap allows, and is let go when it hangs, cannot start or its screen closes")
struct PageHostTests {
    @MainActor
    final class StandIn: PageSessioning {
        var view: WKWebView? = WKWebView()
        var onWord: (@MainActor (PageRelayWord) -> Void)?
        var onHang: (@MainActor () -> Void)?
        var delivered: [(html: String, fallback: String, scripts: Bool)] = []
        var shown: [Bool] = []
        var loaded = 0
        var ended = 0

        func loadRelay() { loaded += 1 }
        func deliver(html: String, fallback: String, scripts: Bool) { delivered.append((html, fallback, scripts)) }
        func viewIsShown(_ isShown: Bool) { shown.append(isShown) }
        func end() {
            ended += 1
            view = nil
        }
    }

    private static func page() throws -> Explanation.Page {
        try JSONDecoder().decode(Explanation.Page.self, from: Data(#"{"html":"<p>chart</p>","fallback":"What the chart shows."}"#.utf8))
    }

    /// A host over a stand-in session, and the stand-in; `session` is `nil` for a gate of the real session that is unmet.
    private static func make(cap: PageHangCap = PageHangCap(limit: 2), secondsToBeReady: Double = 20, session: StandIn? = StandIn()) throws -> (host: PageHost, keeper: PageHangCapKeeper, session: StandIn?, made: Counter) {
        let keeper = PageHangCapKeeper(cap: cap)
        let made = Counter()
        let host = PageHost(page: try page(), keeper: keeper, secondsToBeReady: secondsToBeReady) { onWord, onHang in
            made.count += 1
            session?.onWord = onWord
            session?.onHang = onHang
            return session
        }
        return (host, keeper, session, made)
    }

    @MainActor
    final class Counter { var count = 0 }

    @Test("the relay's ready word gives the page its scripts, once, with the author's text as it is")
    func deliversOnce() async throws {
        let (host, _, session, _) = try Self.make()
        await host.start()
        let stand = try #require(session)
        #expect(stand.loaded == 1 && stand.delivered.isEmpty, "nothing is given before the relay says ready")
        stand.onWord?(.ready)
        stand.onWord?(.ready)
        #expect(stand.delivered.count == 1)
        #expect(stand.delivered.first?.html == "<p>chart</p>" && stand.delivered.first?.fallback == "What the chart shows." && stand.delivered.first?.scripts == true)
        #expect(host.state == .starting)
        stand.onWord?(.beat)
        stand.onWord?(.drawn)
        #expect(host.state == .drawn)
    }

    @Test("after the cap's hung pages no session is made and the words stand in the page's place")
    func capStopsScripts() async throws {
        let (host, keeper, session, made) = try Self.make(cap: PageHangCap(limit: 2, hung: 2))
        await host.start()
        #expect(host.state == .words(.scriptsAreOff) && made.count == 0 && session?.loaded == 0 && host.view == nil)
        #expect(!keeper.cap.allowsScripts)
    }

    @Test("a page that hangs is counted, its words stand in its place and the host holds no session or view; the third page of a Mac run gets no scripts")
    func hangIsCounted() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        for hung in 1...2 {
            let stand = StandIn()
            let host = PageHost(page: try Self.page(), keeper: keeper) { onWord, onHang in
                stand.onWord = onWord
                stand.onHang = onHang
                return stand
            }
            await host.start()
            stand.onWord?(.ready)
            stand.onWord?(.drawn)
            #expect(host.view != nil)
            stand.view = nil
            stand.onHang?()
            #expect(host.state == .words(.hung) && host.view == nil && host.session == nil)
            #expect(keeper.cap.hung == hung)
            stand.onWord?(.drawn)
            #expect(host.state == .words(.hung), "a late word of a page that was let go changes nothing")
        }
        let third = StandIn()
        let made = Counter()
        let host = PageHost(page: try Self.page(), keeper: keeper) { _, _ in
            made.count += 1
            return third
        }
        await host.start()
        #expect(host.state == .words(.scriptsAreOff) && made.count == 0)
    }

    @Test("a run without a cap (an iPhone) lets any number of hung pages be followed by one with scripts")
    func noCapOnAPhone() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: nil))
        for _ in 0..<5 { keeper.recordAHang() }
        let stand = StandIn()
        let host = PageHost(page: try Self.page(), keeper: keeper) { _, _ in stand }
        await host.start()
        #expect(host.state == .starting && stand.loaded == 1)
    }

    @Test("when a gate of the session is unmet there is no session and the words stand in the page's place, uncounted")
    func noSession() async throws {
        let (host, keeper, _, made) = try Self.make(session: nil)
        await host.start()
        #expect(host.state == .words(.scriptsAreOff) && made.count == 1 && keeper.cap.hung == 0)
    }

    @Test("closing the screen ends the session and holds nothing; a page started and closed before its session was made ends it at once")
    func close() async throws {
        let (host, keeper, session, _) = try Self.make()
        await host.start()
        let stand = try #require(session)
        host.close()
        #expect(stand.ended == 1 && host.state == .words(.closed) && host.view == nil && host.session == nil)
        stand.onHang?()
        #expect(keeper.cap.hung == 0 && host.state == .words(.closed), "a hang told after the page was let go is not counted")
        stand.onWord?(.ready)
        #expect(stand.delivered.isEmpty, "a word that comes after the close gives the page nothing")
        host.close()
        #expect(stand.ended == 1, "a second close ends nothing again")

        let late = StandIn()
        let started = PageHost(page: try Self.page(), keeper: PageHangCapKeeper()) { _, _ in
            await Task.yield()
            return late
        }
        let starting = Task { await started.start() }
        await Task.yield()
        started.close()
        await starting.value
        #expect(late.ended == 1 && late.loaded == 0 && started.session == nil)
    }

    @Test("a page is not started twice")
    func startsOnce() async throws {
        let (host, _, session, made) = try Self.make()
        await host.start()
        await host.start()
        #expect(made.count == 1 && session?.loaded == 1)
    }

    @Test("the session is told the page is not shown until the window says so, and then only while both the window and the app say shown")
    func shownRule() async throws {
        let (host, _, session, _) = try Self.make()
        await host.start()
        let stand = try #require(session)
        #expect(stand.shown == [false], "a page starts hidden")
        host.windowIs(shown: true)
        host.appIs(active: false)
        host.appIs(active: false)
        host.appIs(active: true)
        host.windowIs(shown: false)
        host.windowIs(shown: true)
        #expect(stand.shown == [false, true, false, true, false, true], "each change is told once, and a repeat is not told")
    }

    @Test("a window that said it was shown before the session was made is told at once")
    func shownBeforeTheSession() async throws {
        let (host, _, session, _) = try Self.make()
        host.windowIs(shown: true)
        await host.start()
        #expect(session?.shown == [true])
    }

    @Test("a relay that does not say ready in time puts the words in the page's place and ends the session")
    func relayDoesNotComeUp() async throws {
        let (host, _, session, _) = try Self.make(secondsToBeReady: 0.05)
        await host.start()
        for _ in 0..<100 where host.state == .starting { try await Task.sleep(for: .milliseconds(50)) }
        #expect(host.state == .words(.couldNotLoad) && session?.ended == 1 && host.session == nil)
        session?.onWord?(.ready)
        #expect(session?.delivered.isEmpty == true)
    }

    @Test("a relay that said ready is not cut off by the time it has to say it")
    func readyInTime() async throws {
        let (host, _, session, _) = try Self.make(secondsToBeReady: 0.2)
        await host.start()
        session?.onWord?(.ready)
        try await Task.sleep(for: .milliseconds(500))
        #expect(host.state == .starting && session?.ended == 0)
    }

    @Test("what the session's closures hold of the host is weak: a host the screen let go is freed, with its session still alive")
    func hostIsFreed() async throws {
        let stand = StandIn()
        weak var weakHost: PageHost?
        do {
            let host = PageHost(page: try Self.page(), keeper: PageHangCapKeeper()) { onWord, onHang in
                stand.onWord = onWord
                stand.onHang = onHang
                return stand
            }
            weakHost = host
            await host.start()
            host.close()
        }
        #expect(weakHost == nil, "the host is freed when the screen has let it go")
        stand.onHang?()
        stand.onWord?(.ready)
        #expect(stand.delivered.isEmpty)
    }
}
#endif
