#if canImport(WebKit) && canImport(SwiftUI)
import WebKit
#if canImport(UIKit)
import UIKit
#elseif canImport(AppKit)
import AppKit
#endif

/// Where a page's web view is shown in a test. In the test host of an iOS simulator (no application, nothing in the foreground) a web view that is in no window showed a page's first script running after
/// minutes or not at all, and a view in a visible window of its own runs as it does in the app. On a Mac the view needs none.
@MainActor
enum PageHostWindow {
    #if canImport(UIKit)
    private static var windows: [ObjectIdentifier: UIWindow] = [:]
    private static var observers: [ObjectIdentifier: [NSObjectProtocol]] = [:]
    #elseif canImport(AppKit)
    private static var screens: [ObjectIdentifier: (window: NSWindow, observer: NSObjectProtocol)] = [:]
    #endif

    /// Puts the view in a visible window of its own, where a screen shows one.
    static func show(_ view: WKWebView?) {
        #if canImport(UIKit)
        guard let view else { return }
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
        view.frame = window.bounds
        window.addSubview(view)
        window.isHidden = false
        windows[ObjectIdentifier(view)] = window
        #endif
    }

    /// Shows the view as a screen does, on a Mac too, and says when it is shown: a web view in no window, or in one that nothing of it is visible in, has its timers held back and its process suspended after a few seconds,
    /// so a page's beats stop without the page hanging, and the screen tells the session (`PageSession.viewIsShown`). `onVisibility` is called with what the window says now and whenever it changes.
    static func showAsOnScreen(_ view: WKWebView?, onVisibility: @escaping @MainActor (Bool) -> Void) {
        #if canImport(UIKit)
        show(view)
        guard let view, let window = windows[ObjectIdentifier(view)] else { return }
        // The observers are held by the notification center until they are removed: they hold neither the view nor the window, so a page that is let go and never `hide`n is still freed.
        let report: @Sendable (Notification) -> Void = { [weak view, weak window] _ in
            MainActor.assumeIsolated { if let view, let window { onVisibility(isShown(view, in: window)) } }
        }
        let center = NotificationCenter.default
        let names: [Notification.Name] = [UIWindow.didBecomeVisibleNotification, UIWindow.didBecomeHiddenNotification, UIScene.didEnterBackgroundNotification, UIScene.willEnterForegroundNotification, UIScene.didActivateNotification]
        observers[ObjectIdentifier(view)] = names.map { center.addObserver(forName: $0, object: nil, queue: .main, using: report) }
        onVisibility(isShown(view, in: window))
        #elseif canImport(AppKit)
        guard let view else { return }
        _ = NSApplication.shared
        let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: 390, height: 844), styleMask: [.titled], backing: .buffered, defer: false)
        view.frame = NSRect(x: 0, y: 0, width: 390, height: 844)
        window.contentView?.addSubview(view)
        let observer = NotificationCenter.default.addObserver(forName: NSWindow.didChangeOcclusionStateNotification, object: window, queue: .main) { _ in
            MainActor.assumeIsolated { onVisibility(window.occlusionState.contains(.visible)) }
        }
        screens[ObjectIdentifier(view)] = (window, observer)
        window.orderFrontRegardless()
        onVisibility(window.occlusionState.contains(.visible))
        #endif
    }

    #if canImport(UIKit)
    /// What UIKit says of the view now, as a screen would hear it: in its window, the window not hidden and its scene not in the background. A window with no scene says nothing against it.
    private static func isShown(_ view: WKWebView, in window: UIWindow) -> Bool {
        view.window === window && !window.isHidden && !view.isHidden && window.windowScene?.activationState != .background
    }

    private static func stopObserving(_ view: WKWebView) {
        for observer in observers.removeValue(forKey: ObjectIdentifier(view)) ?? [] { NotificationCenter.default.removeObserver(observer) }
    }
    #endif

    /// Closes the windows that are left: a page that was let go took its view out, and the window stayed.
    static func closeAll() {
        #if canImport(UIKit)
        for observer in observers.values.joined() { NotificationCenter.default.removeObserver(observer) }
        observers.removeAll()
        for window in windows.values { window.isHidden = true }
        windows.removeAll()
        #elseif canImport(AppKit)
        for screen in screens.values {
            NotificationCenter.default.removeObserver(screen.observer)
            screen.window.orderOut(nil)
        }
        screens.removeAll()
        #endif
    }

    /// Takes the view out of its window and lets the window go, so that nothing here holds the view.
    static func hide(_ view: WKWebView?) {
        #if canImport(UIKit)
        guard let view, let window = windows.removeValue(forKey: ObjectIdentifier(view)) else { return }
        stopObserving(view)
        view.removeFromSuperview()
        window.isHidden = true
        #elseif canImport(AppKit)
        guard let view, let screen = screens.removeValue(forKey: ObjectIdentifier(view)) else { return }
        NotificationCenter.default.removeObserver(screen.observer)
        view.removeFromSuperview()
        screen.window.orderOut(nil)
        #endif
    }
}
#endif
