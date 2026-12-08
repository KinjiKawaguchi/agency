#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The screen of the row プラグイン: the plugins the node can run, the ones that are on and the ones that can be turned on, each with its switch, and where a plugin is attached to a unit,
/// which is not done here.
public struct PluginsSettingsPage: View {
    private let store: PluginsSettingsStore?

    public init(store: PluginsSettingsStore?) { self.store = store }

    public var body: some View {
        SettingsPage {
            SettingsHead(.plugins)
            if let store {
                PluginsContent(
                    reading: store.reading, pending: store.pending, failures: store.failures,
                    onTurn: { plugin, isOn in Task { await store.turn(plugin, on: isOn) } }, onTryAgain: { Task { await store.refresh() } })
            }
        }
    }
}

/// The page's content, without the store.
struct PluginsContent: View {
    let reading: PluginsReading?
    let pending: Set<String>
    let failures: [String: PluginSwitchFailure]
    var onTurn: ((PluginEntry, Bool) -> Void)?
    var onTryAgain: (() -> Void)?

    var body: some View {
        switch reading {
        case nil:
            EmptyView()
        case .loading, .partial:
            SkeletonCard().accessibilityLabel(Ja.Loading.loading)
        case .unreadable(let failures):
            if let failure = failures.first {
                if failure.why == PluginsSettingsStore.noReason {
                    Text(Ja.Settings.Plugins.unreadable).font(.subheadline).foregroundStyle(Theme.danger).wrapping()
                } else {
                    FailedRegion(what: Ja.Settings.title(of: .plugins), why: failure.why, onTryAgain: onTryAgain)
                }
            }
        case .complete(let catalog, _):
            lists(of: catalog)
        }
    }

    @ViewBuilder
    private func lists(of catalog: PluginCatalog) -> some View {
        // A unit's org is named only where the attachments are in more than one org.
        let isManyOrgs = Set(catalog.plugins.flatMap(\.attachedTo).map(\.org)).count > 1
        SettingsBlock(heading: Ja.Settings.Plugins.onHeading) {
            if catalog.isOn.isEmpty {
                SettingsLine { Text(Ja.Settings.Plugins.noneOn).foregroundStyle(.secondary).wrapping() }
            } else {
                ForEach(catalog.isOn, id: \.id) { plugin in line(plugin, catalog: catalog, isManyOrgs: isManyOrgs) }
            }
        }
        if !catalog.isOff.isEmpty {
            SettingsBlock(heading: Ja.Settings.Plugins.availableHeading, footer: Ja.Settings.Plugins.attachHint) {
                ForEach(catalog.isOff, id: \.id) { plugin in line(plugin, catalog: catalog, isManyOrgs: isManyOrgs) }
            }
        } else {
            Text(Ja.Settings.Plugins.attachHint).font(.footnote).foregroundStyle(.secondary).wrapping().padding(.leading, Theme.rowInset)
        }
    }

    private func line(_ plugin: PluginEntry, catalog: PluginCatalog, isManyOrgs: Bool) -> some View {
        SettingsLine {
            VStack(alignment: .leading, spacing: 4) {
                HStack(alignment: .firstTextBaseline, spacing: 10) {
                    Text(plugin.label).font(.body.weight(.semibold)).wrapping()
                    Spacer(minLength: 0)
                    switchButton(plugin)
                }
                Text(subline(plugin, catalog: catalog, isManyOrgs: isManyOrgs)).font(.subheadline).foregroundStyle(.secondary).wrapping()
                if let keys = keysLine(plugin) { Text(keys).font(.subheadline).foregroundStyle(.secondary).wrapping() }
                if let failure = failures[plugin.id] { Text(Ja.Settings.Plugins.switchFailed(failure)).font(.subheadline).foregroundStyle(Theme.danger).wrapping() }
            }
        }
    }

    private func switchButton(_ plugin: PluginEntry) -> some View {
        let isPending = pending.contains(plugin.id)
        let words = isPending ? (plugin.isOn ? Ja.Settings.Plugins.turningOff : Ja.Settings.Plugins.turningOn) : (plugin.isOn ? Ja.Settings.Plugins.turnOff : Ja.Settings.Plugins.turnOn)
        return Button(words) { onTurn?(plugin, !plugin.isOn) }
            .buttonStyle(.plain).font(.subheadline.weight(.semibold)).foregroundStyle(plugin.isOn ? Color.secondary : Color.accentColor)
            .disabled(isPending)
            .accessibilityLabel(plugin.isOn ? Ja.Settings.Plugins.turnOffLabel(plugin.label) : Ja.Settings.Plugins.turnOnLabel(plugin.label))
    }

    /// What it reads, and while it is on the units it is attached to.
    private func subline(_ plugin: PluginEntry, catalog: PluginCatalog, isManyOrgs: Bool) -> String {
        guard plugin.isOn, !plugin.attachedTo.isEmpty else { return plugin.reads }
        let units = plugin.attachedTo.map { catalog.names.label(of: $0, withOrg: isManyOrgs) }.joined(separator: Ja.Settings.Plugins.separator)
        return "\(plugin.reads) · \(Ja.Settings.Plugins.attachedTo)\(units)"
    }

    /// The keys a plugin uses, by name and whether each is set; nothing for one that uses none, and that they could not be read where the node could not tell.
    private func keysLine(_ plugin: PluginEntry) -> String? {
        guard let keys = plugin.keys else { return Ja.Settings.Plugins.keysUnreadable }
        guard !keys.isEmpty else { return nil }
        return Ja.Settings.Plugins.keys + keys.map { Ja.Settings.Plugins.key($0.name, isSet: $0.isSet) }.joined(separator: Ja.Settings.Plugins.separator)
    }
}
#endif
