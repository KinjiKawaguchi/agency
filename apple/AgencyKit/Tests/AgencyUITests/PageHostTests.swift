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
    private static func make(
        cap: PageHangCap = PageHangCap(limit: 2), secondsToBeReady: Double = 20, session: StandIn? = StandIn(), keeper: PageHangCapKeeper? = nil, clock: Clock = Clock()
    ) throws -> (host: PageHost, keeper: PageHangCapKeeper, session: StandIn?, made: Counter) {
        let keeper = keeper ?? PageHangCapKeeper(cap: cap)
        let made = Counter()
        let host = PageHost(page: try page(), keeper: keeper, secondsToBeReady: secondsToBeReady, now: { clock.seconds }, answerWindow: PageHost.answerWindow) { onWord, onHang in
            made.count += 1
            session?.onWord = onWord
            session?.onHang = onHang
            return session
        }
        return (host, keeper, session, made)
    }

    @MainActor
    final class Counter { var count = 0 }

    @MainActor
    final class Clock { var seconds = 0.0 }

    /// A page that was given its scripts and is shown: the relay said ready, and the window says shown.
    private static func running(on keeper: PageHangCapKeeper, clock: Clock = Clock()) async throws -> (host: PageHost, session: StandIn) {
        let (host, _, session, _) = try make(keeper: keeper, clock: clock)
        host.windowIs(shown: true)
        await host.start()
        let stand = try #require(session)
        stand.onWord?(.ready)
        return (host, stand)
    }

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
        #expect(!keeper.cap.allowsScripts && keeper.cap.running == 0, "a page refused takes no slot")
    }

    @Test("a page that hangs is counted, its words stand in its place and the host holds no session or view; the third page of a Mac run gets no scripts")
    func hangIsCounted() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        for hung in 1...2 {
            let (host, stand) = try await Self.running(on: keeper)
            stand.onWord?(.drawn)
            #expect(host.view != nil && keeper.cap.running == 1)
            stand.view = nil
            stand.onHang?()
            #expect(host.state == .words(.hung) && host.view == nil && host.session == nil)
            #expect(keeper.cap.hung == hung && keeper.cap.running == 0)
            stand.onWord?(.drawn)
            #expect(host.state == .words(.hung), "a late word of a page that was let go changes nothing")
            stand.onHang?()
            #expect(keeper.cap.hung == hung, "a hang told twice is counted once")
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

    @Test("a page the owner leaves a few seconds after it was given its scripts is counted, though the watch never judged it: two of them stop the third (the process of a page may outlive its view)")
    func closedBeforeTheWatchJudges() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        for closed in 1...2 {
            let clock = Clock()
            let (host, stand) = try await Self.running(on: keeper, clock: clock)
            clock.seconds += 4
            host.close()
            #expect(stand.ended == 1 && keeper.cap.hung == closed && keeper.cap.running == 0, "not drawn when it was let go")
        }
        let (host, _, _, made) = try Self.make(keeper: keeper)
        await host.start()
        #expect(host.state == .words(.scriptsAreOff) && made.count == 0)
    }

    @Test("a page that is drawn, beating and shown when the owner leaves it is not counted, and gives its slot back")
    func closedWhileAnswering() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        let clock = Clock()
        let (host, stand) = try await Self.running(on: keeper, clock: clock)
        stand.onWord?(.drawn)
        clock.seconds += 3
        stand.onWord?(.beat)
        clock.seconds += 1
        host.close()
        #expect(keeper.cap.hung == 0 && keeper.cap.running == 0 && keeper.cap.allowsScripts)

        let (justDrawn, justDrawnStand) = try await Self.running(on: keeper, clock: clock)
        justDrawnStand.onWord?(.drawn)
        clock.seconds += 1
        justDrawn.close()
        #expect(keeper.cap.hung == 0 && keeper.cap.running == 0, "drawn a second ago is an answer, with no beat since")
    }

    @Test("a page that was drawn and then went quiet (a loop right after the drawing) is counted when the owner leaves it within the watch's five seconds: two of them stop the third")
    func quietAfterDrawing() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        for closed in 1...2 {
            let clock = Clock()
            let (host, stand) = try await Self.running(on: keeper, clock: clock)
            stand.onWord?(.drawn)
            clock.seconds += 3
            host.close()
            #expect(keeper.cap.hung == closed && keeper.cap.running == 0, "no beat for three seconds")
        }
        let (host, _, _, made) = try Self.make(keeper: keeper)
        await host.start()
        #expect(host.state == .words(.scriptsAreOff) && made.count == 0)
    }

    @Test("the answer window is the relay's beat interval and half a second")
    func answerWindowFollowsTheRelay() throws {
        let files = try #require(PageRelayFiles.bundled())
        let script = String(decoding: files.answer(for: URL(string: "agency-page://relay/frame/page.js")).body, as: UTF8.self)
        let line = try #require(script.split(separator: "\n").first { $0.contains("var BEAT_MS = ") })
        let milliseconds = try #require(Double(line.split(separator: "=").last?.trimmingCharacters(in: .whitespaces) ?? ""))
        #expect(PageHost.answerWindow == milliseconds / 1000 + 0.5)
    }

    @Test("a page drawn whose last beat is older than the answer window, or that is hidden, or whose beat came before it was drawn, is counted when it is let go")
    func silentOrHiddenIsCounted() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 10))
        let clock = Clock()
        let (silent, silentStand) = try await Self.running(on: keeper, clock: clock)
        silentStand.onWord?(.drawn)
        clock.seconds += 6
        silent.close()
        #expect(keeper.cap.hung == 1, "silent for more than the gap")

        let (hidden, hiddenStand) = try await Self.running(on: keeper, clock: clock)
        hiddenStand.onWord?(.drawn)
        hidden.windowIs(shown: false)
        hidden.close()
        #expect(keeper.cap.hung == 2, "hidden when it was let go")

        let (early, earlyStand) = try await Self.running(on: keeper, clock: clock)
        earlyStand.onWord?(.beat)
        early.close()
        #expect(keeper.cap.hung == 3, "a beat before the page was drawn is no answer")
        #expect(keeper.cap.running == 0)
    }

    @Test("a page that was never given its scripts takes a slot and gives it back uncounted, whichever way it is let go")
    func notGivenScriptsIsNotCounted() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        let (closed, _, _, _) = try Self.make(keeper: keeper)
        await closed.start()
        #expect(keeper.cap.running == 1)
        closed.close()
        #expect(keeper.cap.hung == 0 && keeper.cap.running == 0)

        let (slow, _, _, _) = try Self.make(secondsToBeReady: 0.05, keeper: keeper)
        await slow.start()
        for _ in 0..<100 where slow.state == .starting { try await Task.sleep(for: .milliseconds(50)) }
        #expect(slow.state == .words(.couldNotLoad) && keeper.cap.hung == 0 && keeper.cap.running == 0)

        let (noSession, _, _, _) = try Self.make(session: nil, keeper: keeper)
        await noSession.start()
        #expect(noSession.state == .words(.scriptsAreOff) && keeper.cap.hung == 0 && keeper.cap.running == 0)
    }

    @Test("pages started before any of them hung each take a slot: of three hosts started together one is refused")
    func slotsAreTakenAtStart() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: 2))
        let first = try Self.make(keeper: keeper)
        let second = try Self.make(keeper: keeper)
        let third = try Self.make(keeper: keeper)
        async let a: Void = first.host.start()
        async let b: Void = second.host.start()
        async let c: Void = third.host.start()
        _ = await (a, b, c)
        let hosts = [first, second, third]
        #expect(hosts.filter { $0.host.state == .starting }.count == 2 && hosts.filter { $0.host.state == .words(.scriptsAreOff) }.count == 1)
        #expect(hosts.map(\.made.count).reduce(0, +) == 2 && keeper.cap.running == 2, "only two sessions were made")
        try #require(hosts.first { $0.host.state == .starting }).host.close()
        let fourth = try Self.make(keeper: keeper)
        await fourth.host.start()
        #expect(fourth.host.state == .starting, "a slot given back clean is taken again")
    }

    @Test("a run without a cap (an iPhone) lets any number of hung pages be followed by one with scripts")
    func noCapOnAPhone() async throws {
        let keeper = PageHangCapKeeper(cap: PageHangCap(limit: nil))
        for _ in 0..<5 {
            _ = keeper.takeSlot()
            keeper.releaseSlot(mayStillBurn: true)
        }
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
