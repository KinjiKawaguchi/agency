#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// The watch for a page that hangs (agency#4111): its two limits, from a clock the test moves; and the session's order of letting a hung page go, with a page that really hangs.
@MainActor
@Suite("A page that hangs is told by the absence of the relay's signs, and let go in the order that lets the system end its web process")
struct PageHangWatchTests {
    /// A clock that moves only when the test says so, and a wait that returns only then.
    @MainActor
    final class ManualClock {
        private var reading: TimeInterval = 1_000
        private(set) var reads = 0

        /// What the watch reads as the time; each reading is counted.
        var time: TimeInterval {
            reads += 1
            return reading
        }
        private var waiting: CheckedContinuation<Void, Never>?

        func wait() async {
            await withCheckedContinuation { waiting = $0 }
        }

        /// Moves the clock by `seconds` and lets the watch look once.
        func advance(by seconds: TimeInterval) async {
            for _ in 0..<5 where waiting == nil { await Task.yield() }
            reading += seconds
            let next = waiting
            waiting = nil
            next?.resume()
            for _ in 0..<5 { await Task.yield() }
        }
    }

    private func watch(_ clock: ManualClock, limits: PageHangWatch.Limits = PageHangWatch.Limits(toDraw: 10, beatGap: 5), onHang: @escaping () -> Void) -> PageHangWatch {
        PageHangWatch(limits: limits, now: { MainActor.assumeIsolated { clock.time } }, wait: { _ in await clock.wait() }, onHang: onHang)
    }

    @Test("the rule: a page not drawn after its limit, or a drawn page whose last sign is older than its gap, has hung, and not before")
    func theRule() {
        let limits = PageHangWatch.Limits(toDraw: 10, beatGap: 5)
        #expect(!PageHangWatch.hasHung(.none, at: 1_000_000, limits: limits))
        #expect(!PageHangWatch.hasHung(.waiting(since: 100), at: 110, limits: limits))
        #expect(PageHangWatch.hasHung(.waiting(since: 100), at: 110.01, limits: limits))
        #expect(!PageHangWatch.hasHung(.drawn(lastSign: 100), at: 105, limits: limits))
        #expect(PageHangWatch.hasHung(.drawn(lastSign: 100), at: 105.01, limits: limits))
    }

    @Test("a page that is given and never drawn is told hung after the limit to draw, once")
    func neverDrawn() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock) { told += 1 }
        watch.delivered()
        for _ in 0..<40 { await clock.advance(by: 0.25) }
        #expect(told == 0, "ten seconds are not past the limit")
        for _ in 0..<8 { await clock.advance(by: 0.25) }
        #expect(told == 1, "past it, told once: \(told)")
    }

    @Test("a drawn page that keeps beating is never told hung, and one whose beats stop is, after the gap")
    func beatsThenSilence() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock) { told += 1 }
        watch.delivered()
        await clock.advance(by: 1)
        watch.heard(.drawn)
        for _ in 0..<30 {
            await clock.advance(by: 1)
            watch.heard(.beat)
        }
        #expect(told == 0, "a page that beats each second lives on")
        for _ in 0..<16 { await clock.advance(by: 0.25) }
        #expect(told == 0, "four seconds without a beat are inside the gap")
        for _ in 0..<8 { await clock.advance(by: 0.25) }
        #expect(told == 1, "past the gap, told once: \(told)")
    }

    @Test("a beat that comes before the page is drawn is no sign of a drawn page, and the other words are none")
    func onlyTheRightWordsAreSigns() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 3, beatGap: 100)) { told += 1 }
        watch.delivered()
        for _ in 0..<8 {
            await clock.advance(by: 0.25)
            watch.heard(.beat)
            watch.heard(.ready)
            watch.heard(.moved)
        }
        #expect(told == 0)
        for _ in 0..<8 { await clock.advance(by: 0.25) }
        #expect(told == 1, "beats before drawn did not stand for it: \(told)")
    }

    @Test("a watch that is paused tells nothing while the view is hidden, and takes the hidden time out of what the page has been given when it is shown")
    func paused() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 3)) { told += 1 }
        watch.delivered()
        await clock.advance(by: 0.25)
        watch.heard(.drawn)
        watch.pause()
        for _ in 0..<40 { await clock.advance(by: 1) }
        #expect(told == 0, "hidden for 40 s: told \(told)")
        watch.resume()
        for _ in 0..<8 { await clock.advance(by: 0.25) }
        #expect(told == 0, "two seconds after it is shown again are inside the gap")
        for _ in 0..<8 { await clock.advance(by: 0.25) }
        #expect(told == 1, "and after the gap, told: \(told)")
    }

    @Test("a hung page that is shown a little and hidden again and again is told once its shown time adds up to the gap, however short each span of it is")
    func shownInShortSpans() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 5, hidden: 60)) { told += 1 }
        watch.delivered()
        watch.heard(.drawn)
        for _ in 0..<16 { await clock.advance(by: 0.25) }
        #expect(told == 0, "four seconds shown are inside the gap")
        watch.pause()
        for _ in 0..<30 { await clock.advance(by: 1) }
        #expect(told == 0, "thirty seconds hidden are inside the hidden limit")
        watch.resume()
        for _ in 0..<3 { await clock.advance(by: 0.25) }
        #expect(told == 0, "four and three quarters of shown time are inside the gap")
        for _ in 0..<3 { await clock.advance(by: 0.25) }
        #expect(told == 1, "five and a half seconds of shown time in two spans: told \(told)")
    }

    @Test("a page that is not yet drawn is given the time to draw by the time it is shown, and not by the time it is hidden")
    func notDrawnAcrossHiding() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 10, beatGap: 5, hidden: 60)) { told += 1 }
        watch.delivered()
        for _ in 0..<32 { await clock.advance(by: 0.25) }
        #expect(told == 0, "eight seconds shown of ten")
        watch.pause()
        for _ in 0..<30 { await clock.advance(by: 1) }
        watch.resume()
        for _ in 0..<7 { await clock.advance(by: 0.25) }
        #expect(told == 0, "nine and three quarters of shown time are inside the limit")
        for _ in 0..<2 { await clock.advance(by: 0.25) }
        #expect(told == 1, "ten and a quarter seconds of shown time: told \(told)")
    }

    @Test("a hung page shown in many short spans between long hidden ones is told once the shown time adds up")
    func manyShortSpans() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 5, hidden: 60)) { told += 1 }
        watch.delivered()
        watch.heard(.drawn)
        for _ in 0..<12 {
            watch.pause()
            for _ in 0..<20 { await clock.advance(by: 1) }
            watch.resume()
            for _ in 0..<2 { await clock.advance(by: 0.25) }
        }
        #expect(told == 1, "twelve spans of half a second shown, with twenty seconds hidden between: told \(told)")
    }

    @Test("a beat heard while the view is hidden is a sign: only the hidden time after it is taken out, and a hung page is told five seconds of shown time after the last sign")
    func beatWhileHidden() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 5, hidden: 200)) { told += 1 }
        watch.delivered()
        watch.heard(.drawn)
        watch.pause()
        for _ in 0..<30 { await clock.advance(by: 1) }
        watch.heard(.beat)
        for _ in 0..<29 { await clock.advance(by: 1) }
        watch.resume()
        for _ in 0..<19 { await clock.advance(by: 0.25) }
        #expect(told == 0, "four and three quarters of shown time after a beat that was heard while hidden: told \(told)")
        for _ in 0..<2 { await clock.advance(by: 0.25) }
        #expect(told == 1, "five and a quarter seconds after it: told \(told)")
    }

    @Test("a page that is delivered while the view is hidden is given the time to draw from the time it is shown")
    func deliveredWhileHidden() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 10, beatGap: 5, hidden: 200)) { told += 1 }
        watch.pause()
        for _ in 0..<20 { await clock.advance(by: 1) }
        watch.delivered()
        for _ in 0..<20 { await clock.advance(by: 1) }
        watch.resume()
        for _ in 0..<39 { await clock.advance(by: 0.25) }
        #expect(told == 0, "nine and three quarters of shown time are inside the limit: told \(told)")
        for _ in 0..<2 { await clock.advance(by: 0.25) }
        #expect(told == 1, "ten and a quarter seconds of shown time: told \(told)")
    }

    @Test("a page that is drawn while the view is hidden is judged from the time it is shown")
    func drawnWhileHidden() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 5, hidden: 200)) { told += 1 }
        watch.delivered()
        watch.pause()
        for _ in 0..<20 { await clock.advance(by: 1) }
        watch.heard(.drawn)
        for _ in 0..<20 { await clock.advance(by: 1) }
        watch.resume()
        for _ in 0..<19 { await clock.advance(by: 0.25) }
        #expect(told == 0, "four and three quarters of shown time after the page was drawn while hidden: told \(told)")
        for _ in 0..<2 { await clock.advance(by: 0.25) }
        #expect(told == 1, "five and a quarter seconds after it: told \(told)")
    }

    @Test("a healthy page that beats while it is shown is never told, however often it is hidden")
    func healthyAcrossHiding() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 5, hidden: 60)) { told += 1 }
        watch.delivered()
        watch.heard(.drawn)
        for _ in 0..<6 {
            for _ in 0..<4 {
                await clock.advance(by: 1)
                watch.heard(.beat)
            }
            watch.pause()
            for _ in 0..<45 { await clock.advance(by: 1) }
            watch.resume()
        }
        #expect(told == 0, "told: \(told)")
    }

    @Test("a page that stays hidden past the hidden limit is told, hung or not, and one shown before it is not")
    func hiddenTooLong() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 100, beatGap: 3, hidden: 30)) { told += 1 }
        watch.delivered()
        await clock.advance(by: 0.25)
        watch.heard(.drawn)
        watch.pause()
        for _ in 0..<28 { await clock.advance(by: 1) }
        #expect(told == 0, "hidden for 28 s of 30: told \(told)")
        for _ in 0..<8 { await clock.advance(by: 0.25) }
        #expect(told == 0, "hidden for exactly the limit is not past it: told \(told)")
        await clock.advance(by: 0.25)
        #expect(told == 1, "hidden past the limit: told \(told)")
    }

    @Test("a watch that is stopped tells nothing, and one that was not started tells nothing")
    func stopped() async {
        let clock = ManualClock()
        var told = 0
        let watch = watch(clock, limits: PageHangWatch.Limits(toDraw: 1, beatGap: 1)) { told += 1 }
        await clock.advance(by: 100)
        #expect(told == 0, "not started")
        watch.delivered()
        await clock.advance(by: 0.25)
        watch.stop()
        let reads = clock.reads
        for _ in 0..<20 { await clock.advance(by: 1) }
        #expect(told == 0, "stopped")
        #expect(clock.reads == reads, "a stopped watch does not look at the clock again: its loop has ended")
        watch.delivered()
        for _ in 0..<20 { await clock.advance(by: 1) }
        #expect(told == 0, "a stopped watch is not started again")
    }
}
#endif
