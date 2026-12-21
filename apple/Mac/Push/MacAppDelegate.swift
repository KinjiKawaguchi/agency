import AgencyKit
import AgencyModel
import AppKit
import UserNotifications

/// Receives what SwiftUI's lifecycle does not: the device token, and taps on notifications.
@MainActor
final class MacAppDelegate: NSObject, NSApplicationDelegate, UNUserNotificationCenterDelegate {
    let push = PushCoordinator(platform: AppKitPushPlatform())
    let model: MacAppModel

    override init() {
        model = MacAppModel(push: push)
        super.init()
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        ForcedCrash.endIfAsked()
        UNUserNotificationCenter.current().delegate = self
        push.start()
        model.begin()
    }

    /// Closing the window leaves the app running in the menu bar, where its item shows what waits.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        false
    }

    func application(_ application: NSApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        push.didRegister(deviceToken: deviceToken)
    }

    func application(_ application: NSApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        push.didFailToRegister(error)
    }

    /// A notification that arrives while the app is open is listed and sets the badge, and is shown as a banner unless the app's own news banner says the same event.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification,
        withCompletionHandler completionHandler: @escaping @Sendable (UNNotificationPresentationOptions) -> Void
    ) {
        // The kind is read here and the news kinds on the main actor: what the app's own banner says, the system's banner does not say again.
        let kind = PushInFront.newsKind(of: notification.request.content.userInfo)
        Task { @MainActor [push] in
            completionHandler(PushInFront.showsSystemBanner(kind: kind, newsKinds: push.newsKinds) ? [.banner, .list, .badge] : [.list, .badge])
        }
    }

    /// A tap on a notification opens what it leads to, or the inbox when it leads nowhere this app can place. The system's handler is called by
    /// `NotificationTapDelivery`, on the main actor: an `async` method here made it be called from a pool thread, and UIKit aborted the app.
    nonisolated func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse,
        withCompletionHandler completionHandler: @escaping @Sendable () -> Void
    ) {
        let tap = NotificationTap.opening(userInfo: response.notification.request.content.userInfo)
        NotificationTapDelivery.deliver(tap, open: { [push] in push.open($0) }, finish: completionHandler)
    }
}
