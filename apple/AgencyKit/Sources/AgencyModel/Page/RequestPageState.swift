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

/// How many pages that hung this run may be followed by one that runs scripts. On a Mac a hung page's web process can keep a core busy after the page is let go (the process does not end on every system,
/// agency#4565), so after `limit` hung pages in one run no page runs scripts for the rest of the run and every page stands as its words. On an iPhone the process ends with the view, and there is no limit.
public struct PageHangCap: Equatable, Sendable {
    /// The number of hung pages after which scripts stay off, or `nil` for none.
    public let limit: Int?
    /// The pages that hung in this run.
    public let hung: Int

    public init(limit: Int?, hung: Int = 0) {
        self.limit = limit
        self.hung = hung
    }

    /// This system's cap: two hung pages on a Mac, none on an iPhone.
    public static var forThisSystem: PageHangCap {
        #if os(macOS)
        PageHangCap(limit: 2)
        #else
        PageHangCap(limit: nil)
        #endif
    }

    /// Whether the next page may run its scripts.
    public var allowsScripts: Bool {
        guard let limit else { return true }
        return hung < limit
    }

    /// The cap after one more page hung.
    public func afterAHang() -> PageHangCap { PageHangCap(limit: limit, hung: hung + 1) }
}
