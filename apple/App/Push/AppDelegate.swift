import AgencyKit
import AgencyModel
import UIKit
import UserNotifications

/// Receives what SwiftUI's lifecycle does not: the device token, and taps on notifications.
final class AppDelegate: NSObject, UIApplicationDelegate, UNUserNotificationCenterDelegate {
    let push = PushCoordinator(platform: UIKitPushPlatform())

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
        ForcedCrash.endIfAsked()
        UNUserNotificationCenter.current().delegate = self
        OutboxBackground.register()
        push.start()
        return true
    }

    func application(_ application: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken deviceToken: Data) {
        push.didRegister(deviceToken: deviceToken)
    }

    func application(_ application: UIApplication, didFailToRegisterForRemoteNotificationsWithError error: Error) {
        push.didFailToRegister(error)
    }

    /// A push that asks the app to read the desk while it is closed (`content-available`): the widgets show the
    /// result. The app reads nothing when it is in front, where the screens read for themselves.
    func application(_ application: UIApplication, didReceiveRemoteNotification userInfo: [AnyHashable: Any]) async -> UIBackgroundFetchResult {
        guard DeskWake.isWake(userInfo), application.applicationState != .active else { return .noData }
        // What the owner decided and the node has not taken yet is sent first (the wake is a chance to), then the desk is read without it.
        if let retryAt = await BackgroundOutbox.flush(within: .seconds(10)) { OutboxBackground.schedule(at: retryAt) }
        switch await BackgroundDeskRefresh.run(node: NotificationTap.nodeID(in: userInfo)) {
        case .written?: return .newData
        case .notRead?: return .failed
        case nil: return .noData
        }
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
