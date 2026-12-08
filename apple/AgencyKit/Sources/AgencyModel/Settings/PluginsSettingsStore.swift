import AgencyAPI
import Foundation
import Observation

/// Where the plugins of the settings are read from and switched: the home node's Client API. `NodeClient` is the real one.
public protocol PluginsSettingsSource: Sendable {
    func about() async throws -> About
    func plugins() async throws -> PluginList
    func switchPlugin(plugin: String, isOn: Bool) async throws -> PluginEntry
    func orgChart(org: String) async throws -> OrgChartAnswer
}

extension NodeClient: PluginsSettingsSource {}

/// What the owner's settings say of the plugins the node can run: each, in the node's order, and the names of the units they are attached to.
public struct PluginCatalog: Equatable, Sendable {
    public let plugins: [PluginEntry]
    /// The name of an org and of its units as the org's chart gives them; what a chart did not name is said by its id, as the node gave it.
    public let names: PluginUnitNames

    public init(plugins: [PluginEntry], names: PluginUnitNames) {
        self.plugins = plugins
        self.names = names
    }

    public var isOn: [PluginEntry] { plugins.filter(\.isOn) }
    public var isOff: [PluginEntry] { plugins.filter { !$0.isOn } }

    /// The same list with an entry the node answered for a switch in the place of the one it replaces.
    func replacing(_ switched: PluginEntry) -> PluginCatalog {
        PluginCatalog(plugins: plugins.map { $0.id == switched.id ? switched : $0 }, names: names)
    }
}

/// The names of the orgs and units the plugins are attached to, from the orgs' charts.
public struct PluginUnitNames: Equatable, Sendable {
    private struct Key: Hashable, Sendable {
        let org: String
        let unit: String
    }

    private let orgs: [String: String]
    private let units: [Key: String]

    public init() {
        orgs = [:]
        units = [:]
    }

    public init(charts: [OrgChartAnswer]) {
        orgs = Dictionary(charts.map { ($0.org, $0.label) }, uniquingKeysWith: { first, _ in first })
        units = Dictionary(charts.flatMap { chart in chart.units.map { (Key(org: chart.org, unit: $0.id), $0.label) } }, uniquingKeysWith: { first, _ in first })
    }

    /// A unit by its name, with its org's name before it where `withOrg` says the attachments are in more than one org; the id as the node gave it where no chart names it.
    public func label(of unit: UnitRef, withOrg: Bool) -> String {
        let name = units[Key(org: unit.org, unit: unit.unit)] ?? unit.unit
        return withOrg ? "\(orgs[unit.org] ?? unit.org) / \(name)" : name
    }
}

/// Why a switch did not happen, in the kinds the screen has a sentence for: never the node's own words.
public enum PluginSwitchFailure: Equatable, Sendable {
    /// The node did not accept it, or the sign-in is over.
    case refused
    /// The node could not be reached.
    case unreachable
    /// The node could not answer now.
    case couldNotAnswer

    static func of(_ error: Error) -> PluginSwitchFailure {
        switch error {
        case NodeError.notSignedIn, NodeError.sessionExpired: .refused
        case NodeError.http(let status, _): (400..<500).contains(status) ? .refused : .couldNotAnswer
        case NodeError.busy, NodeError.unreadable: .couldNotAnswer
        default: .unreachable
        }
    }
}

public typealias PluginsReading = Reading<PluginCatalog, String>

/// The plugins of the settings' row プラグイン: what the node can run, on or off, and the switch of each. The row is the owner's: a node that does not list the capability `plugins` and
/// one that refuses the read (403) or does not serve it (404) offer nothing and say nothing. A failed refresh leaves what was shown, and a switch changes the entry with the node's
/// answer for it.
@MainActor
@Observable
public final class PluginsSettingsStore {
    /// The reading; `nil` until the node has said it serves plugins to this viewer, and again when it does not.
    public private(set) var reading: PluginsReading?
    /// The plugins whose switch has been asked and not answered.
    public private(set) var pending: Set<String> = []
    /// The plugins whose last switch failed, and how.
    public private(set) var failures: [String: PluginSwitchFailure] = [:]
    @ObservationIgnored private let source: any PluginsSettingsSource

    public init(source: any PluginsSettingsSource) {
        self.source = source
    }

    /// Whether the row is drawn.
    public var isOffered: Bool { reading != nil }

    public func refresh() async {
        guard let about = try? await source.about() else { return }
        guard about.has(.plugins) else { reading = nil; return }
        let next = await read()
        switch next {
        case .cancelled: return
        case .notTheViewers: reading = nil
        case .reading(let answered):
            // What is on screen stays when a refresh fails.
            if reading?.whole != nil, answered.whole == nil { return }
            reading = answered
        }
    }

    /// Turns a plugin on or off. The node's answer takes the place of its entry; a plugin the node no longer has makes the list read again.
    public func turn(_ plugin: PluginEntry, on isOn: Bool) async {
        guard !pending.contains(plugin.id) else { return }
        pending.insert(plugin.id)
        failures[plugin.id] = nil
        defer { pending.remove(plugin.id) }
        do {
            let switched = try await source.switchPlugin(plugin: plugin.id, isOn: isOn)
            if let catalog = reading?.whole { reading = .complete(catalog.replacing(switched)) }
        } catch NodeError.http(404, _) {
            await refresh()
        } catch where DeskStore.isCancelled(error) {
            return
        } catch {
            failures[plugin.id] = PluginSwitchFailure.of(error)
        }
    }

    private enum Outcome {
        case cancelled
        case notTheViewers
        case reading(PluginsReading)
    }

    private func read() async -> Outcome {
        do {
            let list = try await source.plugins().plugins
            return .reading(.complete(PluginCatalog(plugins: list, names: await names(of: list))))
        } catch NodeError.http(403, _) {
            return .notTheViewers
        } catch NodeError.http(404, _) {
            return .notTheViewers
        } catch NodeError.http(503, _) {
            return .reading(.unreadable(failures: [ReadFailure(why: Self.noReason)]))
        } catch NodeError.unreadable {
            return .reading(.unreadable(failures: [ReadFailure(why: Self.noReason)]))
        } catch where DeskStore.isCancelled(error) {
            return .cancelled
        } catch {
            return .reading(.unreadable(failures: [ReadFailure(why: DeskStore.reason(error))]))
        }
    }

    /// The charts of the orgs the plugins are attached in, for the names of their units; a chart that cannot be read leaves its units named by their ids.
    private func names(of plugins: [PluginEntry]) async -> PluginUnitNames {
        var orgs: [String] = []
        for unit in plugins.flatMap(\.attachedTo) where !orgs.contains(unit.org) { orgs.append(unit.org) }
        var charts: [OrgChartAnswer] = []
        for org in orgs {
            if let chart = try? await source.orgChart(org: org) { charts.append(chart) }
        }
        return PluginUnitNames(charts: charts)
    }

    /// The reason of an unreadable read whose reasons are not said: the node could not answer (503, or an answer that cannot be read), which is said plainly.
    public static let noReason = ""
}
