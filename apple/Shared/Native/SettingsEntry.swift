import AgencyKit
import AgencyModel
import AgencyUI
import AgencyWidget
import SwiftUI

/// The settings entry: a list of rows under four headings, and the screen of the row that is open (`SettingsScreen` arranges them by the width). What each screen holds is what only
/// the app has: the home nodes, the key, what it tells the owner, the widgets.
struct SettingsEntry: View {
    let homeNode: HomeNodeURL
    let nodes: any HomeNodeSwitching
    let notifications: NotificationPreferencesStore
    let confirmation: DecisionConfirmation
    let widgets: WidgetPreferencesStore
    let devices: DevicesStore?
    let nodeSpeed: NodeSpeedStore?
    /// What the home node says of the signed-in account, from the desk's read of it.
    let account: SettingsAccount
    let orgPeople: OrgPeopleStore?
    let seatClaims: SeatClaimsStore?
    let recoveryKeys: OrgRecoveryKeysStore?
    let orgHistory: OrgHistoryStore?
    let pluginsSettings: PluginsSettingsStore?
    /// The subscriptions the home node runs on, which the home node's page draws.
    let subscriptions: NodeSubscriptionsStore
    /// What the owner chose about voice input, which the composer's microphone reads.
    let voice: VoiceSettingsStore
    let nodeSendsPushKinds: Bool?
    let pushKinds: [PushKind]
    /// What the system lets the app do about notifications, and the ways to ask it and to its settings.
    let systemNotice: SystemNoticeAccess
    let onSwitchHomeNode: (HomeNodeURL) -> Void
    let onStopPush: (HomeNodeURL) async -> Bool
    let onChangeHomeNode: () -> Void
    /// Opens the organization's tab, where the agents the members page counts are seen.
    let onOpenOrganization: () -> Void
    /// The devices row (`DevicesRow`), which the shell builds: it holds what the session says of this device's key.
    let devicesRow: AnyView
    /// Which row is open: the router's, so that a banner or a tapped notification opens the devices.
    @Binding var open: SettingsOpen
    @State private var isStoppingPush = false
    @State private var cannotStopPush = false
    @State private var isConfirmingLeave = false

    var body: some View {
        SettingsScreen(groups: SettingsGroups.offering(speed: nodeSpeed, people: orgPeople, history: orgHistory, plugins: pluginsSettings, recoveryKeys: recoveryKeys, account: account), values: values, open: $open) { row in
            detail(row)
        }
        // The speed row says the median of the last day, as the web's does: the node is asked once the settings open.
        .task { await readSpeed() }
        // The people row is the owner's: it is offered once the node has given the people of an org the viewer holds the root of.
        .task { await orgPeople?.refresh() }
        // The history row is the owner's too, and is offered the same way.
        .task { await orgHistory?.refresh() }
        // So is the plugins row: it is offered once the node lists `plugins` to this viewer.
        .task { await pluginsSettings?.refresh() }
        // The recovery key row is the owner's too: it is offered once the node has said which orgs' root keys it holds.
        .task { await recoveryKeys?.refresh() }
        .task { await subscriptions.refresh() }
        .alert(Ja.HomeNodes.stopFailedTitle, isPresented: $cannotStopPush) {
            Button(Ja.HomeNodes.leaveAnyway, role: .destructive, action: onChangeHomeNode)
            Button(Ja.HomeNodes.cancel, role: .cancel) {}
        } message: {
            Text(Ja.HomeNodes.stopFailed(homeNode.host))
        }
    }

    private func readSpeed() async {
        guard let nodeSpeed else { return }
        await nodeSpeed.refresh(days: 1)
    }

    private var values: SettingsValues {
        SettingsValues(
            deviceCount: devices.flatMap { $0.isLoaded ? $0.rows.count : nil }, isConfirmationRequired: confirmation.isRequired,
            isNoticeOn: !notifications.preferences.pushKinds.isEmpty, homeNodeHost: homeNode.host, speed: SettingsSpeed(nodeSpeed?.reading(forDays: 1) ?? .loading), voice: voice.summary,
            people: SettingsPeople(orgPeople), history: SettingsHistory(orgHistory), plugins: SettingsPlugins(pluginsSettings),
            recoveryKey: SettingsRecoveryKey(recoveryKeys), isDevicesUnreadable: devices?.isUnreadable == true, noticeAuthorization: systemNotice.authorization,
            account: account
        )
    }

    // MARK: The screen of a row

    @ViewBuilder
    private func detail(_ row: SettingsRow) -> some View {
        switch row {
        case .account: AccountSettingsPage(account: account)
        case .devices: devicesRow
        case .confirm: ConfirmationSettingsPage(confirmation: confirmation)
        case .recoveryKey: RecoveryKeySettingsPage(store: recoveryKeys)
        case .node: nodeScreen
        case .speed: SpeedSettingsPage(store: nodeSpeed)
        case .members: MembersSettingsPage(store: orgPeople, claims: seatClaims, onOpenOrganization: onOpenOrganization)
        case .history: HistorySettingsPage(store: orgHistory)
        case .plugins: PluginsSettingsPage(store: pluginsSettings)
        case .notice: NoticeSettingsPage(notifications: notifications, widgets: widgets, nodeSendsPushKinds: nodeSendsPushKinds, pushKinds: pushKinds, system: systemNotice)
        case .voice: VoiceSettingsPage(voice: voice)
        }
    }

    private var nodeScreen: some View {
        SettingsPage {
            SettingsHead(.node)
            NodeSubscriptionsSection(store: subscriptions)
            HomeNodeSwitcherSections(homeNode: homeNode, nodes: nodes, onSwitch: onSwitchHomeNode, onStopPush: onStopPush)
            SettingsBlock {
                SettingsDestructiveLine(Ja.Desk.changeNode) { isConfirmingLeave = true }.disabled(isStoppingPush)
                if isStoppingPush {
                    SettingsLine { HStack { ProgressView(); Text(Ja.HomeNodes.working).foregroundStyle(.secondary) } }
                }
            }
        }
        // Leaving forgets the sign-in on this device, as forgetting another node asks first: it is not undone by a tap.
        .confirmationDialog(Ja.Desk.changeNode, isPresented: $isConfirmingLeave, titleVisibility: .visible) {
            Button(Ja.HomeNodes.leaveConfirm, role: .destructive, action: leave)
        } message: {
            Text(Ja.HomeNodes.leaveMessage(homeNode.host))
        }
    }

    /// Leaving tells the node to stop its notifications first, while the sign-in still works; when it cannot be told, the
    /// owner decides.
    private func leave() {
        isStoppingPush = true
        Task {
            let isStopped = await onStopPush(homeNode)
            isStoppingPush = false
            if isStopped { onChangeHomeNode() } else { cannotStopPush = true }
        }
    }
}
