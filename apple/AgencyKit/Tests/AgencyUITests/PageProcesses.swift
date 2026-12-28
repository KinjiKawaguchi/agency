#if canImport(WebKit) && canImport(SwiftUI)
import Foundation
import Testing
import WebKit

/// The processes a test's own web views run in. Suites run side by side, so the machine's process list is not one test's: each view is asked for its own processes. WebKit answers only through private
/// properties, which the tests read by key-value coding; nothing of the app does.
enum PageProcesses {
    enum Kind: String {
        case web = "_webProcessIdentifier"
        case network = "_networkProcessIdentifier"
    }

    /// The id of that process of `view`'s, waited for while WebKit starts it. The test fails where it cannot be read.
    @MainActor
    static func id(_ kind: Kind, of view: WKWebView) async throws -> pid_t {
        try #require(view.responds(to: NSSelectorFromString(kind.rawValue)), "WebKit has no \(kind.rawValue)")
        var id: pid_t = 0
        for _ in 0..<900 where id <= 0 {
            id = (view.value(forKey: kind.rawValue) as? NSNumber)?.int32Value ?? 0
            if id <= 0 { try await Task.sleep(for: .milliseconds(100)) }
        }
        return try #require(id > 0 ? id : nil, "no process for \(kind.rawValue)")
    }

    static func isAlive(_ id: pid_t) -> Bool {
        kill(id, 0) == 0 || errno == EPERM
    }

    /// Ends the processes of a test's own hung pages, and only on CI: on a machine that is not a runner nothing here ends a process. A leftover is still recorded by the test that calls this; the processes
    /// of a test run end with it.
    static func endLeftovers(_ mine: Set<pid_t>) {
        #if os(macOS)
        guard ProcessInfo.processInfo.environment["CI"] == "true" else { return }
        for id in mine where id > 0 && isAlive(id) { kill(id, SIGKILL) }
        #endif
    }
}
#endif
