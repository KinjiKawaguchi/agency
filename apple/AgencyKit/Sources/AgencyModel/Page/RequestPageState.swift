import Foundation

/// What a request's page shows, and the only ways it changes. The page is drawn only after the relay said it drew it, and once the words (`fallback`) stand in its place, nothing brings the page back: a
/// page that was let go (it hung, could not load, was refused scripts, or the screen closed) is a session that has ended, and its view is gone.
public enum RequestPageState: Equatable, Sendable {
    /// The page is on its way: the words stand in its place until it is drawn.
    case starting
    /// The relay drew the page.
    case drawn
    /// The words stand in the place of the page.
    case words(Reason)

    public enum Reason: Equatable, Sendable {
        /// The app does not run scripts now: a gate of the session is not met, or too many pages have hung in this run (`PageHangCap`).
        case scriptsAreOff
        /// The page's frame stopped answering, or was not drawn in time, and the page was ended.
        case hung
        /// The relay did not come up, or the web view could not be made.
        case couldNotLoad
        /// The screen of the page was closed.
        case closed
    }

    public enum Event: Equatable, Sendable {
        case drawn
        case hung
        case couldNotLoad
        case scriptsAreOff
        case closed
    }

    public func after(_ event: Event) -> RequestPageState {
        switch (self, event) {
        case (.words, _): return self
        case (_, .closed): return .words(.closed)
        case (_, .hung): return .words(.hung)
        case (_, .couldNotLoad): return .words(.couldNotLoad)
        case (_, .scriptsAreOff): return .words(.scriptsAreOff)
        case (.starting, .drawn), (.drawn, .drawn): return .drawn
        }
    }

    /// Whether the page itself is what is drawn now.
    public var isDrawn: Bool {
        if case .drawn = self { true } else { false }
    }
}

/// How many pages may burn in one run. On a Mac a page whose scripts loop keeps its web process busy after the app has let its view go on some systems (macOS 26.7.3, agency#4565), so a page counts against
/// the cap not only when the watch tells it hung but whenever it is let go while it may still be burning (`PageBurn`). A page that starts takes a slot, and a slot is kept until the page is let go: with
/// `limit` pages counted or running, no other page runs scripts, whatever the windows do. On an iPhone the process ends with the view, and there is no limit.
public struct PageHangCap: Equatable, Sendable {
    /// The number of pages that may be burning or running at once and after, or `nil` for none.
    public let limit: Int?
    /// The pages that were let go while they may still burn.
    public let hung: Int
    /// The pages that run scripts now.
    public let running: Int

    public init(limit: Int?, hung: Int = 0, running: Int = 0) {
        self.limit = limit
        self.hung = hung
        self.running = running
    }

    /// This system's cap: two pages on a Mac, none on an iPhone.
    public static var forThisSystem: PageHangCap {
        #if os(macOS)
        PageHangCap(limit: 2)
        #else
        PageHangCap(limit: nil)
        #endif
    }

    /// Whether the next page may run its scripts: the pages counted and the pages running now are under the limit.
    public var allowsScripts: Bool {
        guard let limit else { return true }
        return hung + running < limit
    }

    /// The cap after a page took a slot to run scripts.
    public func afterAStart() -> PageHangCap { PageHangCap(limit: limit, hung: hung, running: running + 1) }

    /// The cap after a page that held a slot was let go: counted when it may still burn, and its slot freed.
    public func afterALetGo(mayStillBurn: Bool) -> PageHangCap {
        PageHangCap(limit: limit, hung: mayStillBurn ? hung + 1 : hung, running: max(running - 1, 0))
    }
}

/// Whether a page that was given its scripts may still be burning when it is let go: it was not drawn, its last sign (the drawing or a beat) is older than the answer window, or it was not shown (its beats say
/// nothing then). A page that is drawn and beating and shown is answering, so its process is not busy.
public enum PageBurn {
    /// `secondsSinceLastSign` is `nil` for a page that was not drawn.
    public static func mayStillBurn(isGivenScripts: Bool, secondsSinceLastSign: Double?, isShown: Bool, answerWindow: Double) -> Bool {
        guard isGivenScripts else { return false }
        guard isShown, let secondsSinceLastSign else { return true }
        return secondsSinceLastSign > answerWindow
    }
}
