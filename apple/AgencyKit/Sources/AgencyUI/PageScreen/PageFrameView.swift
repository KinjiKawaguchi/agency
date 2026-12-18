#if canImport(SwiftUI) && canImport(WebKit) && canImport(Network)
import AgencyKit
import AgencyModel
import SwiftUI
import WebKit

/// Holds the page's web view in a view of the screen and says to the host whether it is shown: on a Mac it follows the window's occlusion, whether the window is on screen, and the app being hidden; on an
/// iPhone, the window being on screen. The app's own state (the scene) is told by the screen (`PageBlock`). The container keeps no reference to the host's view after the host lets the page go.
@MainActor
final class PageContainer: PlatformView {
    private weak var host: PageHost?
    private var observers: [any NSObjectProtocol] = []

    func attach(_ host: PageHost) {
        self.host = host
        reportAndShow()
    }

    /// Puts the page's view in the container, filling it, and takes it out when the page is gone.
    func reportAndShow() {
        let current = host?.view
        for subview in subviews where subview !== current { subview.removeFromSuperview() }
        if let current, current.superview !== self {
            current.frame = bounds
            current.autoresizingMask = Self.fill
            addSubview(current)
        }
        // A container that has left its window is being taken down with its screen: that is no change of what the window showed, and the host is told the screen closed by `close()`.
        if window != nil { host?.windowIs(shown: windowIsShown) }
    }

    func stopObserving() {
        observers.forEach(NotificationCenter.default.removeObserver)
        observers = []
    }

    #if os(macOS)
    private static let fill: NSView.AutoresizingMask = [.width, .height]

    private var windowIsShown: Bool {
        guard let window else { return false }
        return window.isVisible && window.occlusionState.contains(.visible) && !NSApp.isHidden
    }

    override func viewDidMoveToWindow() {
        super.viewDidMoveToWindow()
        stopObserving()
        // Any window's change or the app's hiding is a reason to read this page's window again; what is read is this window's own state.
        observers = SystemCallback.observe([
            NSWindow.didChangeOcclusionStateNotification, NSWindow.didMiniaturizeNotification, NSWindow.didDeminiaturizeNotification, NSApplication.didHideNotification, NSApplication.didUnhideNotification,
        ]) { [weak self] _ in self?.reportAndShow() }
        reportAndShow()
    }
    #else
    private static let fill: UIView.AutoresizingMask = [.flexibleWidth, .flexibleHeight]

    private var windowIsShown: Bool {
        guard let window else { return false }
        return !window.isHidden && !isHidden
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        stopObserving()
        observers = SystemCallback.observe([UIWindow.didBecomeVisibleNotification, UIWindow.didBecomeHiddenNotification]) { [weak self] _ in self?.reportAndShow() }
        reportAndShow()
    }
    #endif
}

#if os(macOS)
typealias PlatformView = NSView
struct PageFrameView: NSViewRepresentable {
    let host: PageHost
    func makeNSView(context: Context) -> PageContainer { PageContainer() }
    func updateNSView(_ container: PageContainer, context: Context) { container.attach(host) }
    static func dismantleNSView(_ container: PageContainer, coordinator: ()) { container.stopObserving() }
}
#else
typealias PlatformView = UIView
struct PageFrameView: UIViewRepresentable {
    let host: PageHost
    func makeUIView(context: Context) -> PageContainer { PageContainer() }
    func updateUIView(_ container: PageContainer, context: Context) { container.attach(host) }
    static func dismantleUIView(_ container: PageContainer, coordinator: ()) { container.stopObserving() }
}
#endif
#endif
