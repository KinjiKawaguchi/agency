#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The plugins of a unit on its 状態 tab (the web's `PluginPanels`): a panel for each plugin the node says is on and attached to the unit or to a unit above it, and 「＋ プラグインを足す」
/// where the node lists a plugin that can be attached. They are the owner's alone: for a node that serves none, a reader who is not the owner and an org the node does not have,
/// nothing is drawn and nothing is mentioned, and nothing is drawn while they are asked for. What a plugin read is business data that is held in memory only, and a plain cover goes
/// over it whenever the iPhone app is not in front.
struct UnitPluginPanels: View {
    let store: UnitPluginsStore
    let org: String
    let unit: String
    /// The name of a unit of the org, for "App に付いています" and the sheet that adds a plugin.
    let label: (String) -> String
    @State private var isAdding = false
    /// The plugin whose settings are open.
    @State private var settingsOf: String?

    private var isSettingsOpen: Binding<Bool> {
        Binding(get: { settingsOf != nil }, set: { if !$0 { settingsOf = nil } })
    }

    var body: some View {
        switch store.body(of: unit, in: org) {
        case .hidden, .loading:
            EmptyView()
        case .failed:
            Text(Ja.Plugins.unread).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .signInEnded:
            Text(Ja.Desk.signInEnded).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .panels(let panels):
            let canAdd = !store.attachable.isEmpty
            if !panels.isEmpty || canAdd {
                VStack(alignment: .leading, spacing: Theme.spacing) {
                    ForEach(panels, id: \.plugin) { panel in
                        PluginPanelView(
                            panel: panel, isReference: PanelRules.isReference(panel, in: unit), attachedTo: label(panel.unit),
                            onSettings: PluginSettingsDraft(panel: panel, in: unit) == nil ? nil : { settingsOf = panel.plugin }
                        ) {
                            await store.detach(org: org, unit: unit, plugin: panel.plugin)
                        }
                    }
                    if canAdd {
                        Button(Ja.Plugins.add) {
                            isAdding = true
                            Task { await store.loadCatalog() }
                        }.buttonStyle(.plain).font(.subheadline).foregroundStyle(Color.accentColor).frame(minHeight: 44)
                    }
                }
                .coveredWhenInactive()
                .sheet(isPresented: $isAdding) {
                    AddPluginSheet(store: store, org: org, unit: unit, unitLabel: label(unit), plugins: store.attachable)
                }
                .sheet(isPresented: isSettingsOpen) {
                    if let panel = panels.first(where: { $0.plugin == settingsOf }), let draft = PluginSettingsDraft(panel: panel, in: unit, specs: store.specs(of: panel.plugin), offersActions: store.offersRuleActions) {
                        PluginSettingsSheet(store: store, org: org, unit: unit, plugin: panel.plugin, name: panel.label, draft: draft)
                    }
                }
            }
        }
    }
}

/// One plugin's panel (the web's `PluginPanel`): its name, what it reads and how often (and where it is attached, when that is a unit above), a way to take it off the unit it is
/// attached to, the rules it keeps on one line, and its body: the parts of its answer drawn as an explanation's are, in the plugin's own name, bars while the first read has not
/// ended, and that it cannot be read for every other state.
struct PluginPanelView: View {
    let panel: Panel
    /// Attached to a unit above the one shown: nothing here changes or removes it.
    let isReference: Bool
    /// The name of the unit it is attached to.
    let attachedTo: String
    /// Opens the plugin's settings: only for a panel of the unit's own attachment that gave it back.
    var onSettings: (() -> Void)?
    let onDetach: () async -> String?
    @State private var isDetaching = false
    @State private var failure: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            head
            if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
            if !panel.rules.isEmpty { Text(Ja.Plugins.rulesLine(panel.rules.map(\.label))).font(.footnote).foregroundStyle(.secondary).wrapping() }
            content
        }
        .card()
    }

    private var head: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(panel.label).font(.headline).wrapping()
            Text(Ja.Plugins.meta(reads: panel.reads, every: Ja.Plugins.every(seconds: panel.everySeconds), attachedTo: isReference ? attachedTo : nil))
                .font(.footnote).foregroundStyle(.secondary).wrapping()
            if !isReference {
                HStack(spacing: 8) {
                    if let onSettings { Button(Ja.Plugins.settings, action: onSettings).buttonStyle(.bordered).font(.subheadline) }
                    Button(Ja.Plugins.detach) { detach() }.buttonStyle(.bordered).font(.subheadline).disabled(isDetaching)
                }
            }
        }
    }

    @ViewBuilder
    private var content: some View {
        switch PanelRules.body(of: panel) {
        case .waiting: SkeletonLines(lines: 3).accessibilityHidden(true)
        case .unread(let failure): Text(Ja.Plugins.unread(because: failure)).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .stale(let readAt, let parts):
            staleNotice(readAt)
            blocks(parts)
        case .parts(let parts): blocks(parts)
        }
    }

    private func blocks(_ parts: [Explanation.Part]) -> some View {
        ForEach(Array(parts.enumerated()), id: \.offset) { _, part in PartBlock(part: part, author: panel.label, stacksTables: true) }
    }

    /// What says that the parts under it are not current: when they were read, with a thin amber rule at its left (the web's `.plugin-stale`).
    private func staleNotice(_ readAt: Date?) -> some View {
        Text(readAt.map { Ja.Plugins.stale(readAt: JaFormat.dateTime($0)) } ?? Ja.Plugins.staleUndated)
            .font(.footnote).wrapping()
            .padding(.leading, Theme.ruleWidth + 7)
            .overlay(alignment: .leading) { Theme.warning.frame(width: Theme.ruleWidth).accessibilityHidden(true) }
    }

    private func detach() {
        isDetaching = true
        failure = nil
        Task {
            failure = await onDetach()
            isDetaching = false
        }
    }
}

/// The sheet that adds a plugin to a unit (the web's `AddPluginSheet`): the plugins that can be attached, one chosen (one that is attached already cannot be), and 足す. The
/// attachment takes the plugin's own defaults.
struct AddPluginSheet: View {
    let store: UnitPluginsStore
    let org: String
    let unit: String
    let unitLabel: String
    let plugins: [PluginEntry]
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: String?
    @State private var failure: String?
    @State private var isSaving = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.Plugins.addTitle).font(.title3.weight(.semibold)).wrapping()
                Text(Ja.Plugins.addIn(unitLabel)).font(.subheadline).foregroundStyle(.secondary).wrapping()
                list
                if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
                buttons
            }
            .padding(Theme.gutter)
        }
        .coveredWhenInactive()
        .presentationDetents([.medium, .large])
        .roundSheet()
    }

    private var buttons: some View {
        VStack(spacing: 8) {
            Button(action: save) { Text(Ja.Plugins.confirmAdd).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                .disabled(chosen == nil || isSaving)
            Button { dismiss() } label: { Text(Ja.Plugins.cancel).font(.headline).frame(maxWidth: .infinity) }
                .buttonStyle(.bordered)
                .controlSize(.large)
                .disabled(isSaving)
        }
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(plugins, id: \.id) { plugin in
                let isTaken = plugin.isAttached(to: unit, in: org)
                Button { chosen = plugin.id } label: {
                    HStack(alignment: .top, spacing: 8) {
                        VStack(alignment: .leading, spacing: 2) {
                            Text(isTaken ? Ja.Plugins.taken(plugin.label) : plugin.label).font(.body.weight(.semibold)).wrapping()
                            Text(plugin.reads).font(.footnote).foregroundStyle(.secondary).wrapping()
                        }
                        Spacer(minLength: 0)
                        if chosen == plugin.id { Image(systemName: "checkmark").foregroundStyle(Color.accentColor).accessibilityHidden(true) }
                    }
                    .frame(minHeight: 44)
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .disabled(isTaken || isSaving)
                .opacity(isTaken ? 0.5 : 1)
                .card(selected: chosen == plugin.id)
                .accessibilityAddTraits(chosen == plugin.id ? .isSelected : [])
            }
        }
    }

    private func save() {
        guard let plugin = chosen else { return }
        isSaving = true
        failure = nil
        Task {
            failure = await store.attach(org: org, unit: unit, plugin: plugin)
            isSaving = false
            if failure == nil { dismiss() }
        }
    }
}
#endif
