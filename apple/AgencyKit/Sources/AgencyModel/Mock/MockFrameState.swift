import Foundation

/// What a mock's frame shows, and the only ways it changes. A page is drawn only from what the take-out gave (`page` holds that, never the author's page as it came), and once the
/// frame has fallen back to the words it stays there: nothing brings the page back.
public enum MockFrameState: Equatable, Sendable {
    /// The page is being taken apart: the words stand in the frame meanwhile.
    case preparing
    /// The page the take-out gave.
    case page(String)
    /// The words (`fallback`) stand in the place of the page.
    case fallback(Reason)

    public enum Reason: Equatable, Sendable {
        /// The take-out failed, did not settle, or ran out of time.
        case takeOutFailed
        /// The web view could not load the page, or could not be made.
        case couldNotLoad
        /// The page tried to go somewhere after its first load (a navigation the frame cancelled).
        case navigated
    }

    public enum Event: Equatable, Sendable {
        case takenOut(String?)
        case loadFailed
        case navigationAttempt
    }

    public func after(_ event: Event) -> MockFrameState {
        switch (self, event) {
        case (.fallback, _): return self
        case (.preparing, .takenOut(let page)): return page.map { .page($0) } ?? .fallback(.takeOutFailed)
        case (.page, .takenOut): return self
        case (_, .loadFailed): return .fallback(.couldNotLoad)
        case (_, .navigationAttempt): return .fallback(.navigated)
        }
    }

    /// Whether the page is what is drawn now.
    public var isPage: Bool {
        if case .page = self { true } else { false }
    }
}
