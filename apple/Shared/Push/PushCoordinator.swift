import AgencyKit
import AgencyModel
import Observation
import os
import UserNotifications

/// Asks for notification permission at the right moment, registers with Apple, and keeps what the
/// shell needs: the device registration to tell the node, and where a tapped notification leads.
@MainActor
@Observable
final class PushCoordinator {
    private static let deferredAtKey = "pushPromptDeferredAt"
    private static let logger = Logger(subsystem: "agency.app", category: "push")

    /// Set once Apple has given this device a token.
    private(set) var registration: PushRegistration?
    /// Where a tapped notification leads, until the shell takes it.
    private(set) var pendingTap: NotificationTap?
    /// Whether the one-line explanation is on screen.
    var isShowingPrompt = false
    /// What the system lets the app do about notifications; `nil` until it has been read. Read again each time the app comes to the front, because the owner changes it in the system's settings.
    private(set) var authorization: NotificationAuthorization?

    /// The kinds the app's own news banner shows now. A push of one of them is not shown by the system while the app is in front, because the news banner says it; none until the
    /// shell has a session, so that the system's banner is the default.
    private(set) var newsKinds: Set<EventKind> = []

    @ObservationIgnored private let platform: any PushPlatform
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let center: UNUserNotificationCenter
    @ObservationIgnored private var isSignedIn = false

    init(platform: any PushPlatform, defaults: UserDefaults = .standard, center: UNUserNotificationCenter = .current()) {
        self.platform = platform
        self.defaults = defaults
        self.center = center
    }

    /// Called at launch: a permission given earlier needs a fresh token each time.
    func start() {
        Task { await refresh() }
    }

    /// Called when the home node's page has loaded, which means the owner is signed in.
    func noteSignedIn() {
        guard !isSignedIn else { return }
        isSignedIn = true
        Task { await refresh() }
    }

    /// `nil` while there is no session: no banner of the app's own is shown then.
    func setNewsKinds(_ kinds: Set<EventKind>?) {
        if let kinds {
            newsKinds = kinds
        } else {
            newsKinds = []
        }
    }

    func open(_ tap: NotificationTap) {
        pendingTap = tap
    }

    @discardableResult
    func takePendingTap() -> NotificationTap? {
        defer { pendingTap = nil }
        return pendingTap
    }

    func acceptPrompt() {
        Task {
            let isGranted = (try? await center.requestAuthorization(options: [.alert, .sound, .badge])) ?? false
            if isGranted { platform.registerForRemoteNotifications() }
            await refreshAuthorization()
        }
    }

    func deferPrompt() {
        defaults.set(Date(), forKey: Self.deferredAtKey)
    }

    func didRegister(deviceToken: Data) {
        guard let token = PushToken(deviceToken: deviceToken), let environment = Self.environment else {
            Self.logger.error("Cannot build a push registration: empty token or unknown environment")
            return
        }
        registration = PushRegistration(token: token, environment: environment, label: platform.deviceLabel)
    }

    func didFailToRegister(_ error: Error) {
        Self.logger.error("Registration for remote notifications failed: \(error.localizedDescription, privacy: .public)")
    }

    func openSystemSettings() {
        platform.openNotificationSettings()
    }

    /// Reads what the system lets the app do, for the settings.
    func refreshAuthorization() async {
        authorization = Self.authorization(of: await center.notificationSettings())
    }

    private func refresh() async {
        let settings = await center.notificationSettings()
        authorization = Self.authorization(of: settings)
        let step = PushPromptPolicy.next(
            authorization: Self.authorization(of: settings),
            isSignedIn: isSignedIn,
            lastDeferredAt: defaults.object(forKey: Self.deferredAtKey) as? Date,
            now: Date()
        )
        switch step {
        case .register: platform.registerForRemoteNotifications()
        case .askForPermission: isShowingPrompt = true
        case .nothing: break
        }
    }

    private static func authorization(of settings: UNNotificationSettings) -> NotificationAuthorization {
        switch settings.authorizationStatus {
        case .notDetermined: .notDetermined
        case .authorized, .provisional, .ephemeral: .authorized
        default: .denied
        }
    }

    /// The APNs environment this build is signed for, from the `aps-environment` entitlement value
    /// that project.yml also puts in Info.plist.
    private static var environment: PushEnvironment? {
        (Bundle.main.object(forInfoDictionaryKey: "AgencyAPNsEnvironment") as? String)
            .flatMap(PushEnvironment.init(apsEnvironment:))
    }
}
