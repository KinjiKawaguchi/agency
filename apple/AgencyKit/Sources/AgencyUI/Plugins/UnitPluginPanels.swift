#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The plugins of a unit on its 状態 tab: a panel for each plugin the node says is on and attached to the unit or to a unit above it, and the way to add one. They are the owner's
/// alone: for a node that serves none, a reader who is not the owner and an org the node does not have, nothing is drawn and nothing is mentioned. What a plugin read is business data
/// that is held in memory only, and a plain cover goes over it whenever the iPhone app is not in front.
struct UnitPluginPanels: View {
    let store: UnitPluginsStore
    let org: String
    let unit: String
    /// The name of a unit of the org, for "OSS に付いています" and the sheet that adds a plugin.
    let label: (String) -> String
    @State private var isAdding = false

    var body: some View {
        switch store.body(of: unit, in: org) {
        case .hidden:
            EmptyView()
        case .loading:
            SkeletonLines(lines: 3).card().accessibilityHidden(true)
        case .failed(let reason):
            FailedRegion(what: Ja.Plugins.name, why: reason) { Task { await store.refresh(org: org, unit: unit) } }
        case .signInEnded:
            Text(Ja.Desk.signInEnded).font(.subheadline).foregroundStyle(.secondary).wrapping()
        case .panels(let panels):
            VStack(alignment: .leading, spacing: Theme.spacing) {
                ForEach(panels, id: \.plugin) { panel in
                    PluginPanelView(panel: panel, isReference: PanelRules.isReference(panel, in: unit), attachedTo: label(panel.unit)) {
                        await store.detach(org: org, unit: unit, plugin: panel.plugin)
                    }
                }
                Button(Ja.Plugins.add) { isAdding = true }.buttonStyle(.plain).font(.subheadline).foregroundStyle(Color.accentColor).frame(minHeight: 44)
            }
            .coveredWhenInactive()
            .sheet(isPresented: $isAdding) {
                AddPluginSheet(store: store, org: org, unit: unit, unitLabel: label(unit), attached: Set(panels.map(\.plugin)))
            }
        }
    }
}

/// One plugin's panel: its name, what it reads and how often (and where it is attached, when that is a unit above), a way to take it off the unit it is attached to, and what it
/// says: the parts of its answer drawn as an explanation's are, in the plugin's own name, or in their place a sentence of the app's for a read that has not ended, an answer that is
/// old (drawn dimmed, with its time) and a read that did not work, with its reason.
struct PluginPanelView: View {
    let panel: Panel
    /// Attached to a unit above the one shown: nothing here changes or removes it.
    let isReference: Bool
    /// The name of the unit it is attached to.
    let attachedTo: String
    let onDetach: () async -> String?
    @State private var isDetaching = false
    @State private var failure: String?

    var body: some View {
        let standing = PanelRules.standing(of: panel)
        VStack(alignment: .leading, spacing: 8) {
            head
            if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
            body(standing)
        }
        .card()
        .opacity(isStale(standing) ? 0.6 : 1)
    }

    private var head: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(panel.label).font(.headline).wrapping()
            Text(Ja.Plugins.meta(reads: panel.reads, every: Ja.Plugins.every(seconds: panel.everySeconds), attachedTo: isReference ? attachedTo : nil))
                .font(.footnote).foregroundStyle(.secondary).wrapping()
            if !isReference {
                Button(Ja.Plugins.detach) { detach() }.buttonStyle(.bordered).font(.subheadline).disabled(isDetaching)
                    .accessibilityLabel(Ja.Plugins.detachLabel(panel.label))
            }
        }
    }

    @ViewBuilder
    private func body(_ standing: PanelRules.PanelStanding) -> some View {
        let notice = PanelRules.notice(for: standing)
        if !notice.isEmpty { NoticeLines(lines: notice) }
        if case .waiting = standing { SkeletonLines(lines: 3).accessibilityHidden(true) }
        ForEach(Array(PanelRules.partsShown(of: panel).enumerated()), id: \.offset) { _, part in PartBlock(part: part, author: panel.label, stacksTables: true) }
    }

    private func isStale(_ standing: PanelRules.PanelStanding) -> Bool {
        if case .stale = standing { true } else { false }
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

/// The first line of a notice and, smaller under it, the rest.
private struct NoticeLines: View {
    let lines: [String]

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            if let first = lines.first { Text(first).font(.subheadline).wrapping() }
            ForEach(Array(lines.dropFirst().enumerated()), id: \.offset) { _, line in Text(line).font(.footnote).foregroundStyle(.secondary).wrapping() }
        }
    }
}

/// The sheet that adds a plugin to a unit: the plugins the node can run and has on, those already attached to the unit or above it marked and not to be chosen, and 足す. Settings
/// of the plugin that attaches take what the node takes by default; the sheet of settings is another slice.
struct AddPluginSheet: View {
    let store: UnitPluginsStore
    let org: String
    let unit: String
    let unitLabel: String
    let attached: Set<String>
    @Environment(\.dismiss) private var dismiss
    @State private var chosen: String?
    @State private var failure: String?
    @State private var isSaving = false

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                Text(Ja.Plugins.addTitle).font(.title3.weight(.semibold)).wrapping()
                Text(Ja.Plugins.addIn(unitLabel)).font(.subheadline).foregroundStyle(.secondary).wrapping()
                switch store.catalog {
                case .loading: SkeletonLines(lines: 3).accessibilityHidden(true)
                case .failed(let reason): Text(Ja.Loading.couldNotLoad(Ja.Plugins.name, why: reason)).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                case .list(let plugins): list(plugins.filter(\.isOn))
                }
                if let failure { Text(failure).font(.subheadline).wrapping().notice(Theme.danger) }
                buttons
            }
            .padding(Theme.gutter)
        }
        .coveredWhenInactive()
        .task { await store.loadCatalog() }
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
        }
    }

    @ViewBuilder
    private func list(_ plugins: [PluginEntry]) -> some View {
        if plugins.isEmpty {
            Text(Ja.Plugins.noneInstalled).font(.subheadline).foregroundStyle(.secondary).wrapping()
        } else {
            VStack(alignment: .leading, spacing: 8) {
                ForEach(plugins, id: \.id) { plugin in
                    let isAttached = attached.contains(plugin.id)
                    Button { chosen = plugin.id } label: {
                        HStack(alignment: .top, spacing: 8) {
                            VStack(alignment: .leading, spacing: 2) {
                                Text(plugin.label).font(.body.weight(.semibold)).wrapping()
                                Text(isAttached ? Ja.Plugins.alreadyAttached : plugin.reads).font(.footnote).foregroundStyle(.secondary).wrapping()
                            }
                            Spacer(minLength: 0)
                            if chosen == plugin.id { Image(systemName: "checkmark").foregroundStyle(Color.accentColor).accessibilityHidden(true) }
                        }
                        .frame(minHeight: 44)
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .disabled(isAttached)
                    .opacity(isAttached ? 0.5 : 1)
                    .card(selected: chosen == plugin.id)
                    .accessibilityAddTraits(chosen == plugin.id ? .isSelected : [])
                }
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
