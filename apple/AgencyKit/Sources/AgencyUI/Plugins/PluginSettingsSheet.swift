#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The sheet of a plugin's settings on a unit (the owner's mock, 「‹name›の設定」): how often it is read, the limits of its rules, the plugin's own settings, and what a broken rule does, which is to mark the unit in the tree (the one thing
/// the node takes in this version). 保存する sends the attachment again with what was chosen and what the node gave back as it came.
struct PluginSettingsSheet: View {
    let store: UnitPluginsStore
    let org: String
    let unit: String
    let plugin: String
    let name: String
    @State var draft: PluginSettingsDraft
    @Environment(\.dismiss) private var dismiss
    @State private var failure: String?
    @State private var isSaving = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.Plugins.settingsTitle(name)).font(.title3.weight(.semibold)).wrapping()
                if draft.settingsChanged { Text(Ja.PluginSettings.changed).font(.subheadline).wrapping().notice(Theme.warning) }
                interval
                columns
                marking
                if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
                buttons
            }
            .padding(Theme.gutter)
        }
        .coveredWhenInactive()
        .presentationDetents([.medium, .large])
        .roundSheet()
    }

    private var interval: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.Plugins.intervalLabel).font(.footnote).foregroundStyle(.secondary)
            Picker(Ja.Plugins.intervalLabel, selection: $draft.everySeconds) {
                ForEach(draft.intervals, id: \.self) { seconds in Text(Ja.Plugins.every(seconds: seconds)).tag(seconds) }
            }
            .labelsHidden()
            .pickerStyle(.menu)
            .frame(minHeight: 44, alignment: .leading)
        }
    }

    /// The rules' limits and the plugin's own settings: side by side where the sheet is wide (a Mac window, from 720 points of window), one under the other otherwise, and only the one there
    /// is when the other has nothing to show.
    @ViewBuilder
    private var columns: some View {
        if draft.rules.isEmpty || draft.settings.isEmpty {
            VStack(alignment: .leading, spacing: Theme.spacing) { limits; ownSettings }
        } else {
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .top, spacing: 24) {
                    limits.frame(maxWidth: .infinity, alignment: .topLeading)
                    ownSettings.frame(maxWidth: .infinity, alignment: .topLeading)
                }
                .frame(minWidth: Self.sideBySideWidth)
                VStack(alignment: .leading, spacing: Theme.spacing) { limits; ownSettings }
            }
        }
    }

    /// The width of the sheet's content from which the two columns stand side by side.
    private static let sideBySideWidth: CGFloat = 680

    @ViewBuilder
    private var ownSettings: some View {
        if !draft.settings.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.PluginSettings.title).font(.footnote).foregroundStyle(.secondary)
                ForEach($draft.settings) { $field in SettingFieldRow(field: $field) }
            }
        }
    }

    @ViewBuilder
    private var limits: some View {
        if !draft.rules.isEmpty {
            VStack(alignment: .leading, spacing: 4) {
                Text(Ja.PluginLimits.title).font(.footnote).foregroundStyle(.secondary)
                ForEach($draft.rules) { $field in RuleLimitRow(field: $field) }
                Text(Ja.PluginLimits.note).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    private var marking: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(Ja.Plugins.onBrokenLabel).font(.footnote).foregroundStyle(.secondary)
            Toggle(Ja.Plugins.markOption, isOn: $draft.marks).font(.subheadline).frame(minHeight: 44)
            if draft.offersActions {
                Toggle(Ja.Plugins.notifyOption, isOn: $draft.notifies).font(.subheadline).frame(minHeight: 44)
                Toggle(Ja.Plugins.requestOption, isOn: $draft.requests).font(.subheadline).frame(minHeight: 44)
                Text(Ja.Plugins.requestNote).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
        }
    }

    private var buttons: some View {
        VStack(spacing: 8) {
            Button(action: save) { Text(Ja.Plugins.save).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(isSaving || !draft.canSave)
            Button { dismiss() } label: { Text(Ja.Plugins.cancel).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(isSaving)
        }
    }

    private func save() {
        isSaving = true
        failure = nil
        Task {
            failure = await store.save(org: org, unit: unit, plugin: plugin, draft: draft)
            isSaving = false
            if failure == nil { dismiss() }
        }
    }
}
#endif
