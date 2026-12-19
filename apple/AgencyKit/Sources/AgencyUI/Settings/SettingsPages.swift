#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import AgencyWidget
import SwiftUI

/// The screen of the row that says whether a decision is confirmed before it is signed: the same value as the confirmation's own 「次回から、この確認を表示しない」.
public struct ConfirmationSettingsPage: View {
    private let confirmation: DecisionConfirmation

    public init(confirmation: DecisionConfirmation) { self.confirmation = confirmation }

    public var body: some View {
        SettingsPage {
            SettingsHead(.confirm)
            SettingsBlock(footer: Ja.Settings.confirmHint) {
                SettingsSwitch(isOn: Binding(get: { confirmation.isRequired }, set: { confirmation.set(isRequired: $0) })) {
                    VStack(alignment: .leading, spacing: 2) {
                        Text(Ja.Settings.confirmSwitch)
                        Text(confirmation.isRequired ? Ja.Settings.confirmShown : Ja.Settings.confirmHidden).font(.footnote).foregroundStyle(.secondary)
                    }
                }
            }
        }
    }
}

/// The screen of the notice row: what is shown while the app is open and what is sent while it is closed, and whether the widgets show titles.
public struct NoticeSettingsPage: View {
    private let notifications: NotificationPreferencesStore
    private let widgets: WidgetPreferencesStore
    private let nodeSendsPushKinds: Bool?
    private let pushKinds: [PushKind]
    private let system: SystemNoticeAccess

    public init(notifications: NotificationPreferencesStore, widgets: WidgetPreferencesStore, nodeSendsPushKinds: Bool?, pushKinds: [PushKind], system: SystemNoticeAccess) {
        self.system = system
        self.notifications = notifications
        self.widgets = widgets
        self.nodeSendsPushKinds = nodeSendsPushKinds
        self.pushKinds = pushKinds
    }

    public var body: some View {
        SettingsPage {
            SettingsHead(.notice)
            SystemNoticeBlock(access: system)
            NotificationSettingsSections(store: notifications, nodeSendsKinds: nodeSendsPushKinds, pushKinds: pushKinds)
            // A node that keeps titles off devices keeps them off the widgets, and the block says so.
            SettingsBlock(footer: widgets.nodeHidesTitles == true ? WidgetWording.nodeHidesTitles : WidgetWording.showTitlesFooter) {
                SettingsSwitch(WidgetWording.showTitles, isOn: Binding(get: { widgets.isSwitchOn }, set: { widgets.setShowsTitles($0) }))
                    .disabled(widgets.nodeHidesTitles == true)
            }
        }
    }
}

/// The screen of the speed row: the node's response times, drawn only for the owner.
public struct SpeedSettingsPage: View {
    private let store: NodeSpeedStore?

    public init(store: NodeSpeedStore?) { self.store = store }

    public var body: some View {
        SettingsPage {
            SettingsHead(.speed)
            if let store { NodeSpeedSection(store: store) }
        }
    }
}

/// The screen of the voice row: voice input on or off, the language, and where the audio is turned into words, with the agreement to send it to Apple's servers where the
/// language goes there. The microphone in the composer opens this row when voice is off or has no agreement yet: nothing about voice is chosen under the field.
public struct VoiceSettingsPage: View {
    private let voice: VoiceSettingsStore

    public init(voice: VoiceSettingsStore) { self.voice = voice }

    public var body: some View {
        SettingsPage {
            SettingsHead(.voice)
            if voice.summary == .unavailable {
                SettingsBlock { SettingsLine { Text(Ja.Settings.Voice.unavailable).foregroundStyle(.secondary).wrapping() } }
            } else {
                SettingsBlock { SettingsSwitch(Ja.Settings.Voice.use, isOn: Binding(get: { voice.isOn }, set: { voice.setOn($0) })) }
                if voice.isOn { choices }
            }
        }
    }

    @ViewBuilder
    private var choices: some View {
        SettingsBlock { SettingsLine { VoiceLanguageTabs(voice: voice) } }
        switch voice.place {
        case .onDevice:
            SettingsBlock { SettingsLine { Text(Ja.Settings.Voice.onDevice).foregroundStyle(.secondary).wrapping() } }
        case .viaServers(let isAgreed):
            SettingsBlock {
                SettingsLine { Text(Ja.Settings.Voice.note).wrapping() }
                if isAgreed {
                    SettingsLine { Text(Ja.Settings.Voice.agreed).foregroundStyle(.secondary).wrapping() }
                    SettingsLine { Button(Ja.Settings.Voice.withdraw) { voice.withdraw() }.buttonStyle(.bordered) }
                } else {
                    SettingsLine { Button(Ja.Settings.Voice.agree) { voice.agree() }.buttonStyle(.bordered) }
                }
            }
        case .unavailable(let why):
            SettingsBlock { SettingsLine { Text(why == .languageNotSupported ? Ja.Talk.Voice.languageNotSupported : Ja.Talk.Voice.notAvailableNow).foregroundStyle(.secondary).wrapping() } }
        }
    }
}
#endif
