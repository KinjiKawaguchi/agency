import AgencyKit
import UIKit
import UserNotifications

/// Receives what SwiftUI's lifecycle does not: the device token, and taps on notifications.
///
/// The notification methods run on the main actor, as the rest of the class does. The system's completion for them is called when the method returns, and UIKit's own work
/// after a tap (the snapshot and the state of the app) asserts that it is on the main thread: a `nonisolated` method returned on a thread of the concurrency pool and the
/// app aborted on a tap (the iPad, iPadOS 26.5, 0.5.0).
@MainActor
final class AppDelegate: NSObject, UIApplicationDelegate, @preconcurrency UNUserNotificationCenterDelegate {
    let push = PushCoordinator(platform: UIKitPushPlatform())

    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]? = nil
    ) -> Bool {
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

    /// A notification that arrives while the app is open still shows as a banner and sets the badge.
    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        willPresent notification: UNNotification
    ) async -> UNNotificationPresentationOptions {
        [.banner, .list, .badge]
    }

    func userNotificationCenter(
        _ center: UNUserNotificationCenter,
        didReceive response: UNNotificationResponse
    ) async {
        guard let tap = NotificationTap(userInfo: response.notification.request.content.userInfo) else { return }
        await push.open(tap)
    }
}
