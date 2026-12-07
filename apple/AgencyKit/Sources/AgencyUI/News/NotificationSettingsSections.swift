#if canImport(SwiftUI)
import AgencyModel
import SwiftUI

/// What the app tells the owner, as two blocks of a settings screen: while the app is open, and while it is closed.
/// A switch for each kind of news; the text wraps, so nothing here is wider than the screen.
public struct NotificationSettingsSections: View {
    private let store: NotificationPreferencesStore
    private let nodeSendsKinds: Bool?
    private let pushKinds: [PushKind]

    /// - Parameter nodeSendsKinds: `false` when the home node is older than kinds and sends requests only; the
    ///   other kinds cannot be turned on then, and the screen says why. `nil` while the node has not said: the screen
    ///   claims nothing about the node.
    ///   - pushKinds: the kinds of push the node sends (`PushKind.offered(by:)`), each a switch.
    public init(store: NotificationPreferencesStore, nodeSendsKinds: Bool? = nil, pushKinds: [PushKind] = PushKind.offered(by: nil)) {
        self.store = store
        self.nodeSendsKinds = nodeSendsKinds
        self.pushKinds = pushKinds
    }

    public var body: some View {
        SettingsBlock(heading: Ja.NotificationSettings.appOpenHeading, footer: Ja.NotificationSettings.appOpenFooter) {
            ForEach(EventKind.allCases, id: \.self) { kind in
                SettingsSwitch(
                    Ja.NotificationSettings.title(of: kind),
                    isOn: Binding(get: { store.preferences.bannerKinds.contains(kind) }, set: { store.setBanner(kind, isOn: $0) })
                )
            }
        }
        SettingsBlock(
            heading: Ja.NotificationSettings.appClosedHeading,
            footer: nodeSendsKinds == false ? Ja.NotificationSettings.requestsOnly + Ja.NotificationSettings.appClosedFooter : Ja.NotificationSettings.appClosedFooter
        ) {
            ForEach(pushKinds, id: \.self) { kind in
                SettingsSwitch(
                    Ja.NotificationSettings.title(of: kind),
                    isOn: Binding(get: { store.preferences.pushKinds.contains(kind) }, set: { store.setPush(kind, isOn: $0) })
                )
                .disabled(kind != .request && nodeSendsKinds == false)
            }
        }
    }
}
#endif
