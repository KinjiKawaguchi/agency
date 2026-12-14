#if canImport(WebKit) && canImport(SwiftUI)
import WebKit
#if canImport(UIKit)
import UIKit
#endif

/// Where a page's web view is shown in a test. In the test host of an iOS simulator (no application, nothing in the foreground) a web view that is in no window showed a page's first script running after
/// minutes or not at all, and a view in a visible window of its own runs as it does in the app. On a Mac the view needs none.
@MainActor
enum PageHostWindow {
    #if canImport(UIKit)
    private static var windows: [ObjectIdentifier: UIWindow] = [:]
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

    /// Takes the view out of its window and lets the window go, so that nothing here holds the view.
    static func hide(_ view: WKWebView?) {
        #if canImport(UIKit)
        guard let view, let window = windows.removeValue(forKey: ObjectIdentifier(view)) else { return }
        view.removeFromSuperview()
        window.isHidden = true
        #endif
    }
}
#endif
