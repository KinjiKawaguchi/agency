import Foundation
import Testing

/// The notification delegates answer on the main actor. The system's completion for `userNotificationCenter(_:didReceive:)` is called when the method returns, and UIKit's work after
/// a tap asserts the main thread: `nonisolated` methods returned on a thread of the concurrency pool, and the iPad app aborted on a tap (0.5.0). The sources are read, as
/// `TicketsScreenGuardTests` does, because the apps' targets are not part of the package.
@Suite("The notification delegates run on the main actor")
struct NotificationDelegateGuardTests {
    private static let delegates = ["App/Push/AppDelegate.swift", "Mac/Push/MacAppDelegate.swift"]

    private static func code(_ path: String, from file: String = #filePath) throws -> String {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(path), encoding: .utf8))
    }

    @Test("no method of a notification delegate is nonisolated")
    func notNonisolated() throws {
        for path in Self.delegates {
            let code = try Self.code(path)
            #expect(code.contains("userNotificationCenter("), Comment(rawValue: "\(path) has the notification methods"))
            #expect(!code.contains("nonisolated"), Comment(rawValue: "\(path) has a nonisolated method: its completion is called off the main thread"))
        }
    }

    @Test("the conformance is @preconcurrency, because the system's parameters are not Sendable and the methods are isolated")
    func isPreconcurrency() throws {
        for path in Self.delegates {
            let code = try Self.code(path)
            #expect(code.contains("@preconcurrency UNUserNotificationCenterDelegate"), Comment(rawValue: "\(path) does not conform with @preconcurrency"))
        }
    }

    @Test("the delegate class is on the main actor, so that its methods are")
    func isMainActor() throws {
        for path in Self.delegates {
            let code = try Self.code(path)
            #expect(code.contains("@MainActor final class"), Comment(rawValue: "\(path) is not marked @MainActor"))
        }
    }
}
