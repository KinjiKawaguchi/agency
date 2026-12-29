#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The settings: the list of four headings on a phone, and the list beside a screen from 720 points. Drawn from the model's own groups and values, with no navigation
/// (a rendering cannot draw it); each test leaves a PNG when `AGENCY_SNAPSHOT_DIR` is set.
@MainActor
@Suite("Settings screens", .serialized)
struct SettingsSnapshotTests {
    private let values = SettingsValues(deviceCount: 3, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "home.acme.example", account: .named("Alice"))

    private func list(selected: SettingsRow?) -> some View {
        SettingsList(groups: SettingsGroups.standard, values: values, selected: selected, open: { _ in }).padding(16)
    }

    @Test("a phone shows the list, with a value only where the app knows one", arguments: [ColorScheme.light, .dark])
    func phone(scheme: ColorScheme) {
        let unread = SettingsValues(deviceCount: nil, isConfirmationRequired: false, isNoticeOn: false, homeNodeHost: "home.acme.example")
        let known = Snapshot.capture("settings-list", list(selected: nil), scheme: scheme)
        let loading = Snapshot.capture("settings-list-unread", SettingsList(groups: SettingsGroups.standard, values: unread, selected: nil, open: { _ in }).padding(16), scheme: scheme)
        #expect(!known.png.isEmpty && !loading.png.isEmpty)
        #expect(known.size.width == Snapshot.phoneWidth && known.size.height > 300)
    }

    @Test("from 720 points the list stands beside the screen of the open row, which is marked", arguments: [ColorScheme.light, .dark])
    func wide(scheme: ColorScheme) {
        let layout = InboxLayout(width: 900)
        #expect(layout.isSplit)
        let split = InboxSplit(layout: layout) {
            list(selected: .confirm)
        } detail: {
            VStack(alignment: .leading, spacing: 12) {
                SettingsHead(.confirm)
                Text(Ja.Settings.confirmShown).font(.footnote).foregroundStyle(.secondary)
                Text(Ja.Settings.confirmHint).font(.footnote).foregroundStyle(.secondary)
            }.padding(16)
        }
        let result = Snapshot.capture("settings-split", split.frame(width: 868, alignment: .topLeading), scheme: scheme, width: 900)
        #expect(!result.png.isEmpty && result.size.width == 900)
    }
}
#endif
