#if canImport(SwiftUI) && canImport(WebKit) && os(macOS)
import Foundation

/// How long the tests that run the take-out in a real web view wait for it. The app gives up after `MockSandbox.takeOutTimeout` (five seconds, so that a page that never answers is
/// not waited for); in a whole run of the package, with the web view started among many suites, one pass takes 3.5 seconds, and a busy run takes more than the five, so the app's
/// limit made these tests fail by their timing and not by what they check. The limit itself is tested in `MockTakeOutTests`.
enum MockWait {
    static let takeOut: Duration = .seconds(60)
}
#endif
