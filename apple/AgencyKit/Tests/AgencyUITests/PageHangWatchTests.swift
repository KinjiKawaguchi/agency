#if canImport(WebKit) && canImport(SwiftUI) && canImport(Network)
import Foundation
import Testing
import WebKit
@testable import AgencyUI

/// The watch for a page that hangs (agency#4111): its two limits, from a clock the test moves; and the session's order of letting a hung page go, with a page that really hangs.
@MainActor
@Suite("A page that hangs is told by the absence of the relay's signs, and let go in the order that frees its process")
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

    @Test("a watch that is paused tells nothing while the view is hidden, and gives the page its whole limit again when it is shown")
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
