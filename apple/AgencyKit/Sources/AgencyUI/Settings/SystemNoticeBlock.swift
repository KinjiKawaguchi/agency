#if canImport(SwiftUI)
import AgencyKit
import AgencyModel
import SwiftUI

/// What the page of notifications needs from the system: whether it lets the app tell the owner (`nil` until it has been read), the way to ask it, and the way to its settings.
public struct SystemNoticeAccess {
    public let authorization: NotificationAuthorization?
    public let onAsk: () -> Void
    public let onOpenSettings: () -> Void

    public init(authorization: NotificationAuthorization?, onAsk: @escaping () -> Void, onOpenSettings: @escaping () -> Void) {
        self.authorization = authorization
        self.onAsk = onAsk
        self.onOpenSettings = onOpenSettings
    }
}

/// The top of the notifications page when the system is what keeps the app from telling the owner: a notice that says so with the way to the system's settings, or, where the system
/// has not been asked, the button that asks. Nothing where the system allows it, or has not been read.
struct SystemNoticeBlock: View {
    let access: SystemNoticeAccess

    var body: some View {
        switch access.authorization {
        case .denied:
            SettingsBlock {
                SettingsLine { Text(Ja.NotificationSettings.systemOff).wrapping().notice(Theme.warning) }
                SettingsLine { Button(Ja.NotificationSettings.openSettings, action: access.onOpenSettings).buttonStyle(.bordered) }
            }
        case .notDetermined:
            SettingsBlock {
                SettingsLine { Text(Ja.NotificationSettings.notAsked).foregroundStyle(.secondary).wrapping() }
                SettingsLine { Button(Ja.NotificationSettings.turnOn, action: access.onAsk).buttonStyle(.borderedProminent) }
            }
        case .authorized, nil:
            EmptyView()
        }
    }
}
#endif
