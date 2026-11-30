import AgencyKit
import AgencyModel
import AgencyUI
import AgencyWidget
import SwiftUI

/// The settings: a list of rows under four headings, and the screen of the row that is open (`SettingsScreen` arranges them by the width). What each screen holds is what only
/// the app has: the home nodes, the key, what it tells the owner, the widgets.
struct SettingsSheet: View {
    let homeNode: HomeNodeURL
    let nodes: any HomeNodeSwitching
    let notifications: NotificationPreferencesStore
    let confirmation: DecisionConfirmation
    let widgets: WidgetPreferencesStore
    let devices: DevicesStore?
    let nodeSpeed: NodeSpeedStore?
    let nodeSendsPushKinds: Bool?
    let pushKinds: [PushKind]
    let onSwitchHomeNode: (HomeNodeURL) -> Void
    let onStopPush: (HomeNodeURL) async -> Bool
    let onChangeHomeNode: () -> Void
    let onResetKey: () -> Void
    /// Closes the settings and opens the list of the devices that can sign.
    let onOpenDevices: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var confirmsReset = false
    @State private var isStoppingPush = false
    @State private var cannotStopPush = false

    var body: some View {
        SettingsScreen(groups: SettingsGroups.offering(speed: nodeSpeed), values: values, onClose: { dismiss() }) { row in
            detail(row)
        }
        // The speed row says the median of the last day, as the web's does: the node is asked once the settings open.
        .task { await readSpeed() }
        .confirmationDialog(Ja.Device.reset, isPresented: $confirmsReset, titleVisibility: .visible) {
            Button(Ja.Device.resetConfirm, role: .destructive, action: onResetKey)
        } message: {
            Text(Ja.Key.resetExplain(.platform))
        }
        .alert(Ja.HomeNodes.stopFailedTitle, isPresented: $cannotStopPush) {
            Button(Ja.HomeNodes.leaveAnyway, role: .destructive, action: onChangeHomeNode)
            Button(Ja.HomeNodes.cancel, role: .cancel) {}
        } message: {
            Text(Ja.HomeNodes.stopFailed(homeNode.host))
        }
        .presentationDetents([.large])
    }

    private func readSpeed() async {
        guard let nodeSpeed else { return }
        if nodeSpeed.days == 1 { await nodeSpeed.refresh() } else { await nodeSpeed.choose(days: 1) }
    }

    private var values: SettingsValues {
        SettingsValues(
            deviceCount: devices.flatMap { $0.isLoaded ? $0.rows.count : nil }, isConfirmationRequired: confirmation.isRequired,
            isNoticeOn: !notifications.preferences.pushKinds.isEmpty, homeNodeHost: homeNode.host, speed: SettingsSpeed(nodeSpeed?.answers[1])
        )
    }

    // MARK: The screen of a row

    @ViewBuilder
    private func detail(_ row: SettingsRow) -> some View {
        switch row {
        case .devices: devicesScreen
        case .confirm: confirmScreen
        case .node: nodeScreen
        case .speed: speedScreen
        case .notice: noticeScreen
        }
    }

    /// The devices that can sign are the devices screen's: this opens it. The key of this device can be made again from here.
    private var devicesScreen: some View {
        Form {
            Section { SettingsHead(.devices) }
            Section { Button(Ja.Tabs.devices, action: onOpenDevices) }
            Section(footer: Text(Ja.Key.resetExplain(.platform))) {
                Button(Ja.Device.reset, role: .destructive) { confirmsReset = true }
            }
        }
    }

    /// The same value as the confirmation's own "次回から、この確認を表示しない".
    private var confirmScreen: some View {
        Form {
            Section { SettingsHead(.confirm) }
            Section(footer: Text(Ja.Settings.confirmHint)) {
                Toggle(isOn: Binding(get: { confirmation.isRequired }, set: { confirmation.set(isRequired: $0) })) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(Ja.Settings.confirmSwitch)
                        Text(confirmation.isRequired ? Ja.Settings.confirmShown : Ja.Settings.confirmHidden).font(.footnote).foregroundStyle(.secondary)
                    }
                }
            }
        }
    }

    private var nodeScreen: some View {
        Form {
            Section { SettingsHead(.node) }
            HomeNodeSwitcherSections(homeNode: homeNode, nodes: nodes, onSwitch: onSwitchHomeNode, onStopPush: onStopPush)
            Section {
                Button(Ja.Desk.changeNode, role: .destructive, action: leave).disabled(isStoppingPush)
            }
        }
    }

    private var speedScreen: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 12) {
                SettingsHead(.speed)
                if let nodeSpeed { NodeSpeedSection(store: nodeSpeed) }
            }
            .padding(16)
        }
    }

    private var noticeScreen: some View {
        Form {
            Section { SettingsHead(.notice) }
            NotificationSettingsSections(store: notifications, nodeSendsKinds: nodeSendsPushKinds, pushKinds: pushKinds)
            widgetSection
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

    /// Whether the owner is asked to confirm before a decision is signed and sent: the same value as the confirmation's own "次回から、この確認を表示しない".
    private var confirmationSection: some View {
        Section {
            Picker(Ja.InboxItem.confirmRow, selection: Binding(get: { confirmation.isRequired }, set: { confirmation.set(isRequired: $0) })) {
                Text(Ja.InboxItem.confirmShown).tag(true)
                Text(Ja.InboxItem.confirmHidden).tag(false)
            }
        }
    }

    /// Whether the widgets show titles. A node that keeps titles off devices keeps them off the widgets, and the row says so.
    private var widgetSection: some View {
        Section(footer: Text(widgets.nodeHidesTitles == true ? WidgetWording.nodeHidesTitles : WidgetWording.showTitlesFooter)) {
            Toggle(WidgetWording.showTitles, isOn: Binding(get: { widgets.isSwitchOn }, set: { widgets.setShowsTitles($0) }))
                .disabled(widgets.nodeHidesTitles == true)
        }
    }
}
