import Foundation
import Testing

/// The app's notification delegates take the system's handler as it is and give it to `NotificationTapDelivery`, which calls it on the main actor. A method that is `async` has
/// the handler called by the compiler's thunk on the thread the method ended on, and UIKit aborts the app when a tap's handler is called off the main thread: that was every tap on
/// a notification on the iPhone and the iPad. The app target is not compiled on Linux, so the sources are read here.
@Suite("Notification delegates")
struct NotificationDelegateGuardTests {
    private static func collapsed(_ relative: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent(relative), encoding: .utf8)
        let code = text.split(separator: "\n", omittingEmptySubsequences: false).filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
        return code.joined(separator: " ").split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let delegates = ["App/Push/AppDelegate.swift", "Mac/Push/MacAppDelegate.swift"]

    @Test("a tap is handed over with the system's handler, through the delivery, and the handler is the delivery's finish", arguments: delegates)
    func tapGoesThroughTheDelivery(path: String) throws {
        let text = try Self.collapsed(path)
        #expect(text.contains("didReceive response: UNNotificationResponse, withCompletionHandler completionHandler: @escaping @Sendable () -> Void ) {"))
        #expect(text.contains("let tap = NotificationTap.opening(userInfo: response.notification.request.content.userInfo)"))
        #expect(text.contains("NotificationTapDelivery.deliver(tap, open: { [push] in push.open($0) }, finish: completionHandler)"))
    }

    @Test("no delegate method of the notification centre is async: its handler would be called from the thread the method ended on", arguments: delegates)
    func noAsyncDelegateMethod(path: String) throws {
        let text = try Self.collapsed(path)
        #expect(!text.contains("didReceive response: UNNotificationResponse ) async"))
        #expect(!text.contains("willPresent notification: UNNotification ) async"))
        #expect(!text.contains("push.open(tap)"), "the tap is opened inside the delivery, on the main actor, and not awaited from a nonisolated method")
        #expect(text.contains("withCompletionHandler completionHandler: @escaping @Sendable (UNNotificationPresentationOptions) -> Void ) { let kind = PushInFront.newsKind(of: notification.request.content.userInfo) Task { @MainActor [push] in completionHandler(PushInFront.showsSystemBanner(kind: kind, newsKinds: push.newsKinds) ? [.banner, .list, .badge] : [.list, .badge]) } }"), "the system's banner is left out for what the news banner says, and the handler is called on the main actor")
    }

    @Test("the shell tells the coordinator which kinds the news banner shows, from the news store, and the coordinator has none until it does", arguments: ["Shared/Shell/ShellChrome.swift"])
    func newsKindsAreFollowed(path: String) throws {
        let chrome = try Self.collapsed(path)
        #expect(chrome.contains(".onChange(of: model.session?.news.shownKinds, initial: true) { _, kinds in model.push.setNewsKinds(kinds) }"))
        let coordinator = try Self.collapsed("Shared/Push/PushCoordinator.swift")
        #expect(coordinator.contains("private(set) var newsKinds: Set<EventKind> = []"))
        #expect(coordinator.contains("func setNewsKinds(_ kinds: Set<EventKind>?) { if let kinds { newsKinds = kinds } else { newsKinds = [] } }"))
    }
}
