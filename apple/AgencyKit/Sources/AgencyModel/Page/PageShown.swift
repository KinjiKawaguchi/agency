import Foundation

/// Whether a page's view is shown now, from the two things that decide it: the window the view is in (it is in one, the window is on screen and not covered, and the app is not hidden) and the app's own
/// state (on an iPhone, the scene is active; on a Mac, the scene is not in the background). A page that is not shown is not told hung for the time it is not (`PageHangWatch.pause`): a web view that is
/// not shown has its timers held back, so its beats stop without the page hanging. Nothing is shown until the window says so.
public struct PageShown: Equatable, Sendable {
    public let windowIsShown: Bool
    public let appIsActive: Bool

    public init(windowIsShown: Bool = false, appIsActive: Bool = true) {
        self.windowIsShown = windowIsShown
        self.appIsActive = appIsActive
    }

    public var isShown: Bool { windowIsShown && appIsActive }

    public func windowIs(shown: Bool) -> PageShown { PageShown(windowIsShown: shown, appIsActive: appIsActive) }

    public func appIs(active: Bool) -> PageShown { PageShown(windowIsShown: windowIsShown, appIsActive: active) }
}
