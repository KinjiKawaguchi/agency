#if canImport(SwiftUI) && canImport(WebKit) && os(macOS)
import Foundation

/// How long the tests that run the take-out in a real web view wait for it. The app gives up after `MockSandbox.takeOutTimeout` (five seconds, so that a page that never answers is
/// not waited for); in a whole run of the package, with the web view started among many suites, one pass takes 3.5 seconds, and a run on a machine that other builds are using takes
/// minutes (a page took more than a minute with the load above 150), so the app's limit made these tests fail by their timing and not by what they check. The limit here is for a
/// pass that never answers, which is the most a run waits for one page. The app's limit itself is tested in `MockTakeOutTests`.
enum MockWait {
    static let takeOut: Duration = .seconds(300)
}
#endif
