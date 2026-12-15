#if canImport(WebKit) && canImport(Network)
import Foundation

/// Tells when a page that runs its scripts has hung (agency#4111): its web process is busy, and only the app can end it. The relay says `drawn` when the page is drawn and then `beat` once a second for as
/// long as the page's frame answers; a page that hangs stops answering, and so no beat comes. Two limits, both from the app's own clock: a page that has been given and is not drawn within `toDraw`
/// (it hangs while it loads, so the relay never gets to say `drawn` nor to beat), and a drawn page whose last beat is older than `beatGap`. The watch ends itself when it has told, and when it is stopped.
@MainActor
final class PageHangWatch {
    struct Limits: Equatable, Sendable {
        let toDraw: TimeInterval
        let beatGap: TimeInterval
        /// How long a page may stay hidden: its timers are held back then, so the beats say nothing, but a page that stays hidden for longer than this is let go, hung or not.
        let hidden: TimeInterval

        init(toDraw: TimeInterval, beatGap: TimeInterval, hidden: TimeInterval = 60) {
            self.toDraw = toDraw
            self.beatGap = beatGap
            self.hidden = hidden
        }

        static let standard = Limits(toDraw: 10, beatGap: 5)
    }

    private enum Phase {
        case idle
        case waitingForDrawn(since: TimeInterval)
        case drawn(lastSign: TimeInterval)
        case over
    }

    private let limits: Limits
    private let now: () -> TimeInterval
    private let wait: (TimeInterval) async -> Void
    private let onHang: () -> Void
    private var phase = Phase.idle
    private var loop: Task<Void, Never>?
    private var hiddenSince: TimeInterval?

    /// `now` and `wait` are the clock and the sleep of the app; a test gives its own. `onHang` is told once.
    init(limits: Limits = .standard, now: @escaping () -> TimeInterval, wait: @escaping (TimeInterval) async -> Void, onHang: @escaping () -> Void) {
        self.limits = limits
        self.now = now
        self.wait = wait
        self.onHang = onHang
    }

    /// The page was handed to the relay: the first limit starts.
    func delivered() {
        guard case .idle = phase else { return }
        phase = .waitingForDrawn(since: now())
        let wait = self.wait
        loop = Task { [weak self] in
            while !Task.isCancelled {
                await wait(0.25)
                guard !Task.isCancelled, let self else { return }
                if self.hasTold() { return }
            }
        }
    }

    /// A word of the relay: `drawn` and every `beat` after it are signs that the page answers.
    func heard(_ word: PageRelayWord) {
        switch (phase, word) {
        case (.waitingForDrawn, .drawn), (.drawn, .beat): phase = .drawn(lastSign: now())
        default: break
        }
    }

    /// Whether the page has hung at `moment`: the one rule of both limits.
    static func hasHung(_ reading: Reading, at moment: TimeInterval, limits: Limits) -> Bool {
        switch reading {
        case .waiting(let since): return moment - since > limits.toDraw
        case .drawn(let lastSign): return moment - lastSign > limits.beatGap
        case .none: return false
        }
    }

    private static let clock = ContinuousClock()
    private static let start = clock.now

    /// The seconds since the first reading of this clock, which does not go back and does not stop while the device sleeps; the system's boot time is not read for it.
    static func secondsSinceStart() -> TimeInterval {
        let elapsed = start.duration(to: clock.now).components
        return TimeInterval(elapsed.seconds) + TimeInterval(elapsed.attoseconds) / 1e18
    }

    enum Reading: Equatable {
        case none
        case waiting(since: TimeInterval)
        case drawn(lastSign: TimeInterval)
    }

    /// The view is not shown (the app is in the background, the screen is covered): the web view's timers are held back then, so no beat is a sign of nothing. The watch judges nothing by the beats until
    /// `resume()`, and tells at once when the page has stayed hidden for longer than `Limits.hidden`.
    func pause() {
        if hiddenSince == nil { hiddenSince = now() }
    }

    /// The view is shown again: the time it was hidden after the page's last sign is taken out of what the page has been given, so a page is judged by the time it was shown and not by the time it was hidden.
    /// The limits count the shown time of all the spans together, and a page that is shown for a short while and hidden again and again is still ended once the shown time adds up to its limit. A beat heard
    /// while the view was hidden is a sign, and only what came after it is taken out.
    func resume() {
        guard let hiddenSince else { return }
        let moment = now()
        self.hiddenSince = nil
        switch phase {
        case .waitingForDrawn(let since): phase = .waitingForDrawn(since: since + (moment - max(hiddenSince, since)))
        case .drawn(let lastSign): phase = .drawn(lastSign: lastSign + (moment - max(hiddenSince, lastSign)))
        case .idle, .over: break
        }
    }

    func stop() {
        phase = .over
        loop?.cancel()
        loop = nil
    }

    private var reading: Reading {
        switch phase {
        case .idle, .over: return .none
        case .waitingForDrawn(let since): return .waiting(since: since)
        case .drawn(let lastSign): return .drawn(lastSign: lastSign)
        }
    }

    /// Looks at the page once, and tells the host and ends the watch when it has hung; true when it told.
    private func hasTold() -> Bool {
        let moment = now()
        if let hiddenSince {
            guard moment - hiddenSince > limits.hidden else { return false }
        } else {
            guard Self.hasHung(reading, at: moment, limits: limits) else { return false }
        }
        stop()
        onHang()
        return true
    }
}
#endif
