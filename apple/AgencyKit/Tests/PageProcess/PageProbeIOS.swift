#if os(iOS)
import UIKit
import WebKit

/// The iPhone host of the process probe: an app, with a key window that shows the page's view.
@main
final class PageProbeIOS: UIResponder, UIApplicationDelegate {
    var window: UIWindow?

    func application(_ application: UIApplication, didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        let window = UIWindow(frame: CGRect(x: 0, y: 0, width: 390, height: 844))
        window.rootViewController = UIViewController()
        window.makeKeyAndVisible()
        self.window = window
        Task { @MainActor in
            await PageProbeCore.run(arguments: CommandLine.arguments) { view in
                view.frame = window.bounds
                window.rootViewController?.view.addSubview(view)
            }
        }
        return true
    }
}
#endif
