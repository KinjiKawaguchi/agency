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
    /// The subscriptions the home node runs on, which the home node's page draws.
    let subscriptions: NodeSubscriptionsStore
    /// What the owner chose about voice input, which the composer's microphone reads.
    let voice: VoiceSettingsStore
    let nodeSendsPushKinds: Bool?
    let pushKinds: [PushKind]
    let onSwitchHomeNode: (HomeNodeURL) -> Void
    let onStopPush: (HomeNodeURL) async -> Bool
    let onChangeHomeNode: () -> Void
    /// The devices row (`DevicesRow`), which the shell builds: it holds what the session says of this device's key.
    let devicesRow: AnyView
    /// Which row is open: the router's, so that a banner or a tapped notification opens the devices.
    @Binding var open: SettingsOpen
    @State private var isStoppingPush = false
    @State private var cannotStopPush = false

    var body: some View {
        SettingsScreen(groups: SettingsGroups.offering(speed: nodeSpeed), values: values, open: $open) { row in
            detail(row)
        }
        // The speed row says the median of the last day, as the web's does: the node is asked once the settings open.
        .task { await readSpeed() }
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
            isNoticeOn: !notifications.preferences.pushKinds.isEmpty, homeNodeHost: homeNode.host, speed: SettingsSpeed(nodeSpeed?.reading(forDays: 1) ?? .loading), voice: voice.summary
        )
    }

    // MARK: The screen of a row

    @ViewBuilder
    private func detail(_ row: SettingsRow) -> some View {
        switch row {
        case .devices: devicesRow
        case .confirm: confirmScreen
        case .node: nodeScreen
        case .speed: speedScreen
        case .notice: noticeScreen
        case .voice: voiceScreen
        }
    }

    /// Voice input on or off, the language, and where the audio is turned into words, with the agreement to send it to Apple's servers where the language goes there. The microphone in
    /// the composer opens this row when voice is off or has no agreement yet: nothing about voice is chosen under the field.
    private var voiceScreen: some View {
        Form {
            Section { SettingsHead(.voice) }
            if voice.summary == .unavailable {
                Section { Text(Ja.Settings.Voice.unavailable).foregroundStyle(.secondary) }
            } else {
                Section { Toggle(Ja.Settings.Voice.use, isOn: Binding(get: { voice.isOn }, set: { voice.setOn($0) })) }
                if voice.isOn { voiceChoices }
            }
        }
    }

    @ViewBuilder
    private var voiceChoices: some View {
        Section {
            VoiceLanguageTabs(voice: voice)
        }
        switch voice.place {
        case .onDevice:
            Section { Text(Ja.Settings.Voice.onDevice).foregroundStyle(.secondary) }
        case .viaServers(let isAgreed):
            Section {
                Text(Ja.Settings.Voice.note)
                if isAgreed {
                    Text(Ja.Settings.Voice.agreed).foregroundStyle(.secondary)
                } else {
                    Button(Ja.Settings.Voice.agree) { voice.agree() }
                }
            }
        case .unavailable(let why):
            Section { Text(why == .languageNotSupported ? Ja.Talk.Voice.languageNotSupported : Ja.Talk.Voice.notAvailableNow).foregroundStyle(.secondary) }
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
            // The cards draw their own frames: the row of the form lends them its width and nothing else.
            Section { NodeSubscriptionsSection(store: subscriptions).listRowBackground(Color.clear) }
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
