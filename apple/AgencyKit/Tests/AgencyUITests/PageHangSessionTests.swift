#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// A page that really hangs, in a real session (agency#4111): the watch tells, and the page is let go in the order that lets the system end its web process: the view out of its window, the session
/// ending and holding no reference to the view, and then the host told. Whether the system does end the process depends on its version (scripts/ci/page_process.py reads it); the view object itself is
/// freed a moment after the host is told, when WebKit lets go of it.
@MainActor
@Suite("A hung page's session lets its view go before it says so, and a page that does not hang is left alone", .serialized)
struct PageHangSessionTests {
    private final class Record {
        var told = 0
        var isReady = false
        var viewWasGoneWhenTold = false
        var beats: [TimeInterval] = []
        var visibility: PageShownJudge.Visibility = []
        var deliveredAt: TimeInterval?
        var toldAt: TimeInterval?
        weak var session: PageSession?
    }

    private func start(page: String, scripts: Bool = true, limits: PageHangWatch.Limits, record: Record) async throws -> PageSession {
        let hole = try #require(await PageProxyHole.open())
        let files = try #require(PageRelayFiles.bundled())
        let session = try #require(PageSession(rules: await PageRuleStore.list(), files: files, proxy: hole, onWord: { if $0 == .ready { record.isReady = true } else if $0 == .beat { record.beats.append(PageHangWatch.secondsSinceStart()) } }, onHang: {
            record.told += 1
            record.toldAt = PageHangWatch.secondsSinceStart()
            record.viewWasGoneWhenTold = record.session?.view == nil
        }, watchLimits: limits))
        record.session = session
        PageHostWindow.showAsOnScreen(session.view) { isShown in
            record.visibility.append((PageHangWatch.secondsSinceStart(), isShown))
            record.session?.viewIsShown(isShown)
        }
        session.loadRelay()
        try await settle(until: { record.isReady }, seconds: 240)
        #expect(record.isReady, "the relay says ready")
        record.deliveredAt = PageHangWatch.secondsSinceStart()
        session.deliver(html: page, fallback: "fallback", scripts: scripts)
        return session
    }

    private func settle(until isDone: () -> Bool, seconds: Int) async throws {
        for _ in 0..<(seconds * 10) where !isDone() { try await Task.sleep(for: .milliseconds(100)) }
    }

    // The hanging pages here loop through `eval`: the relay stops a loop of the page's own code after 3 s, and code made at run time is the hang that only the watch ends.

    /// A page that hangs after it is drawn is told once, with the session holding no reference to its view, and the view object is freed after.
    private func hangsAfterDrawn() async throws {
        let record = Record()
        let session = try await start(page: "<script>setTimeout(function(){ eval('var started = Date.now(); while (Date.now() - started < 8000) {}') }, 300);</script><p>page</p>", limits: PageHangWatch.Limits(toDraw: 60, beatGap: 2), record: record)
        weak var view = session.view
        try await settle(until: { record.told > 0 }, seconds: 150)
        #expect(record.told == 1, "told once: \(record.told)")
        #expect(record.viewWasGoneWhenTold, "the session held no reference to its view when the host was told")
        expectShownUntilTold(record)
        try await settle(until: { view == nil }, seconds: 30)
        #expect(view == nil, "the view object is freed within thirty seconds of the tell: nothing else holds it")
    }

    /// A page that hangs while it loads, and is never drawn, is told after the limit to draw.
    private func hangsWhileLoading() async throws {
        let record = Record()
        let session = try await start(page: "<script>eval('var started = Date.now(); while (Date.now() - started < 8000) {}')</script><p>page</p>", limits: PageHangWatch.Limits(toDraw: 3, beatGap: 60), record: record)
        try await settle(until: { record.told > 0 }, seconds: 150)
        #expect(record.told == 1, "told once: \(record.told)")
        #expect(record.viewWasGoneWhenTold, "the session held no reference to its view when the host was told")
        #expect(session.view == nil)
        expectShownUntilTold(record)
    }

    /// A page that is drawn and answers is not told hung, however short the gap is made.
    private func aHealthyPageIsLeftAlone() async throws {
        let record = Record()
        let session = try await start(page: "<p>page</p><script>var n = 0;</script>", limits: PageHangWatch.Limits(toDraw: 60, beatGap: 3), record: record)
        try await settle(until: { record.beats.count >= Self.beatsOfAHealthyRow }, seconds: Self.secondsOfAHealthyRow)
        let times = record.beats.map { String(format: "%.2f", $0) }.joined(separator: " ")
        let shown = record.visibility.map { String(format: "%.2f:%@", $0.at, $0.isShown ? "shown" : "hidden") }.joined(separator: " ")
        print("a healthy page: the beats were heard at \(times) (seconds of the watch's clock); the window said \(shown); told \(record.told) times")
        #expect(record.told == 0, "told: \(record.told); the beats were heard at \(times); the window said \(shown)")
        #expect(session.view != nil)
        expectHealthyRowShown(record, beatGap: 3)
        PageHostWindow.hide(session.view)
        session.end()
    }

    private static let beatsOfAHealthyRow = 8

    /// On an iPhone the row waits for its beats, which come while the view is shown. On a Mac the runner may report the window hidden, where a web view's timers are held back and the beats stop, so the row
    /// watches for a fixed time as it did and waiting for beats that cannot come would run into the hidden limit.
    #if canImport(UIKit)
    private static let secondsOfAHealthyRow = 40
    #else
    private static let secondsOfAHealthyRow = 12
    #endif

    /// On an iPhone the view is shown for the whole row, as the screen would tell it (`PageHostWindow` reports what UIKit says), so a row that passed under the hidden rule fails here. On a Mac the runner's
    /// windows may be reported hidden, and the row passes under that rule (the pure rows of `PageHangWatchTests` hold the shown rule).
    private func expectHealthyRowShown(_ record: Record, beatGap: TimeInterval) {
        #if canImport(UIKit)
        let problems = PageShownJudge.healthyProblems(beats: record.beats, visibility: record.visibility, beatGap: beatGap, atLeast: Self.beatsOfAHealthyRow)
        #expect(problems.isEmpty, "\(problems)")
        #endif
    }

    /// The hang row, on an iPhone: the page was told while its view was shown, well before the hidden limit.
    private func expectShownUntilTold(_ record: Record) {
        #if canImport(UIKit)
        guard let deliveredAt = record.deliveredAt else { Issue.record("the page was never delivered"); return }
        let problems = PageShownJudge.hangProblems(deliveredAt: deliveredAt, toldAt: record.toldAt, visibility: record.visibility, within: 20)
        #expect(problems.isEmpty, "\(problems)")
        #endif
    }

    /// The row of a page that is not watched, on an iPhone: the view was reported shown, so that "not told" is the page's and not the hidden rule's.
    private func expectNeverReportedHidden(_ record: Record) {
        #if canImport(UIKit)
        let problems = PageShownJudge.hiddenProblems(record.visibility)
        #expect(problems.isEmpty, "\(problems)")
        #endif
    }

    /// A page given without scripts is not watched, since the relay does not beat for it.
    private func withoutScriptsNoWatch() async throws {
        let record = Record()
        let session = try await start(page: "<p>page</p>", scripts: false, limits: PageHangWatch.Limits(toDraw: 1, beatGap: 1), record: record)
        try await settle(until: { false }, seconds: 8)
        #expect(record.told == 0, "told: \(record.told)")
        expectNeverReportedHidden(record)
        PageHostWindow.hide(session.view)
        session.end()
    }

    /// Ending the page stops the watch: a page that would have hung is not told after it.
    private func endingStopsTheWatch() async throws {
        let record = Record()
        let session = try await start(page: "<script>eval('var started = Date.now(); while (Date.now() - started < 8000) {}')</script><p>page</p>", limits: PageHangWatch.Limits(toDraw: 2, beatGap: 2), record: record)
        PageHostWindow.hide(session.view)
        session.end()
        try await settle(until: { false }, seconds: 8)
        #expect(record.told == 0, "told: \(record.told)")
    }

    /// The scenarios run one after the other, the ones that leave the page alone first: a hung page's process can live on after the page is let go (agency#4565), and a healthy page's beats are judged against
    /// a gap of three seconds that a busy core can overrun.
    @Test("a hung page is told and let go in order, a healthy page and one without scripts are left alone, and ending a page stops its watch")
    func inOrder() async throws {
        defer { PageHostWindow.closeAll() }
        try await aHealthyPageIsLeftAlone()
        try await withoutScriptsNoWatch()
        try await hangsAfterDrawn()
        try await hangsWhileLoading()
        try await endingStopsTheWatch()
    }
}
#endif
