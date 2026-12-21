import AgencyAPI
import Foundation
import Observation

/// Where the plugins are read from and changed: the home node's Client API. `NodeClient` is the real one.
public protocol UnitPluginsSource: Sendable {
    /// What the node says of itself, for the capability `plugins`.
    func about() async throws -> About
    func plugins() async throws -> PluginList
    func orgPlugins(org: String) async throws -> OrgPlugins
    func unitPlugins(org: String, unit: String) async throws -> UnitPlugins
    func attachPlugin(org: String, unit: String, plugin: String, input: PluginAttachInput) async throws -> PluginAttachment
    func detachPlugin(org: String, unit: String, plugin: String) async throws
}

extension NodeClient: UnitPluginsSource {}

/// What the frame of a unit's plugins holds on its 状態 tab.
public enum UnitPanelsBody: Equatable, Sendable {
    /// The node does not serve plugins, or the reader is not the owner (403), or the org is not one it has (404): nothing is drawn and nothing is mentioned.
    case hidden
    /// The first read is awaited: the frame is there and what is read is bars.
    case loading
    /// A read that failed before any worked: the sentence of the failure and a way to read again.
    case failed(String)
    case signInEnded
    /// The panels the node gave, nearest first; an empty list is a unit with no plugin attached, which still offers to add one.
    case panels([Panel])
}

/// The plugins of the org that is shown, as the owner's pages draw them: the panels of a unit on its 状態 tab, the rules on its 目標 tab, the units marked in the org tree, and the
/// ways to attach and detach one.
///
/// A node that does not list `plugins`, and an answer of 403 or 404, mean there is nothing to show: nothing is offered and the org is not asked again. A read that fails keeps what was
/// read before, with the reason. **What a plugin read is business data: it is in memory only, never written to the disk, a notification or a log, and it is asked again for a screen
/// that is shown, not kept for one that is not.**
@MainActor
@Observable
public final class UnitPluginsStore {
    /// What is known of one org's attachments.
    public struct OrgEntry: Equatable, Sendable {
        public var answer: OrgPlugins?
        public var failure: String?
        public var isRefused = false
    }

    /// What is known of one unit's panels.
    public struct UnitEntry: Equatable, Sendable {
        public var answer: UnitPlugins?
        public var failure: String?
        public var isRefused = false
    }

    /// The plugins the node can run, as the sheet that adds one lists them.
    public enum Catalog: Equatable, Sendable {
        case loading
        case failed(String)
        case list([PluginEntry])
    }

    public private(set) var orgs: [String: OrgEntry] = [:]
    public private(set) var units: [UnitKey: UnitEntry] = [:]
    public private(set) var catalog: Catalog = .loading
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    /// Whether the node lists `ruleActions`: only then does it take `notify` and `request` for what a broken rule does, so only then are they offered. False until the node has said.
    public private(set) var offersRuleActions = false

    /// A unit of an org: ids are only unique inside an org.
    public struct UnitKey: Hashable, Sendable {
        public let org: String
        public let unit: String
        public init(org: String, unit: String) {
            self.org = org
            self.unit = unit
        }
    }

    @ObservationIgnored private let source: any UnitPluginsSource
    @ObservationIgnored private var readingOrgs: Set<String> = []
    @ObservationIgnored private var readingUnits: Set<UnitKey> = []

    public init(source: any UnitPluginsSource) {
        self.source = source
    }

    // MARK: Reads

    /// Reads the org's attachments (which units to mark). A read already running for the org is not repeated.
    public func refresh(org: String) async {
        guard orgs[org]?.isRefused != true, readingOrgs.insert(org).inserted else { return }
        defer { readingOrgs.remove(org) }
        do {
            let about = try await source.about()
            guard about.has(.plugins) else {
                orgs[org] = OrgEntry(isRefused: true)
                return
            }
            offersRuleActions = about.has(.ruleActions)
            let answer = try await source.orgPlugins(org: org)
            needsSignIn = false
            orgs[org] = OrgEntry(answer: answer)
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            orgs[org] = OrgEntry(isRefused: true)
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            var entry = orgs[org] ?? OrgEntry()
            entry.failure = DeskStore.reason(error)
            orgs[org] = entry
        }
    }

    /// Reads the panels of a unit. A read already running for the unit is not repeated.
    public func refresh(org: String, unit: String) async {
        let key = UnitKey(org: org, unit: unit)
        guard units[key]?.isRefused != true, readingUnits.insert(key).inserted else { return }
        defer { readingUnits.remove(key) }
        do {
            let about = try await source.about()
            guard about.has(.plugins) else {
                units[key] = UnitEntry(isRefused: true)
                return
            }
            offersRuleActions = about.has(.ruleActions)
            let answer = try await source.unitPlugins(org: org, unit: unit)
            needsSignIn = false
            units[key] = UnitEntry(answer: answer)
            // What can be attached is asked once the panels are known to be the reader's to see, and again when the sheet opens or a plugin is attached or detached.
            if case .list = catalog {} else { await loadCatalog() }
        } catch NodeError.http(let status, _) where status == 403 || status == 404 {
            units[key] = UnitEntry(isRefused: true)
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
        } catch where DeskStore.isCancelled(error) {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            var entry = units[key] ?? UnitEntry()
            entry.failure = DeskStore.reason(error)
            units[key] = entry
        }
    }

    // MARK: What the screens ask

    /// The units of the org that the tree marks with "!": those the node says are marked, and none while it has not answered.
    public func markedUnits(of org: String) -> Set<String> {
        guard let answer = orgs[org]?.answer else { return Set() }
        return PanelRules.markedUnits(answer)
    }

    /// Whether the tree marks the unit.
    public func isMarked(_ unit: String, in org: String) -> Bool { markedUnits(of: org).contains(unit) }

    /// What the unit's 状態 tab holds for the plugins.
    public func body(of unit: String, in org: String) -> UnitPanelsBody {
        if needsSignIn { return .signInEnded }
        guard let entry = units[UnitKey(org: org, unit: unit)] else { return .loading }
        if entry.isRefused { return .hidden }
        if let answer = entry.answer { return .panels(answer.panels) }
        return entry.failure.map { .failed($0) } ?? .loading
    }

    /// The rules the unit keeps, in the node's order, once its panels are read; `nil` while they are not, and none where the node serves none.
    public func rules(of unit: String, in org: String) -> [PanelRules.RuleToKeep]? {
        guard let answer = units[UnitKey(org: org, unit: unit)]?.answer else { return nil }
        return PanelRules.rulesToKeep(answer.panels, in: unit)
    }

    /// Whether the unit's plugins are the reader's to see: not for a node that serves none or a reader who is not the owner.
    public func isOffered(for unit: String, in org: String) -> Bool {
        guard let entry = units[UnitKey(org: org, unit: unit)] else { return !needsSignIn }
        return !entry.isRefused
    }

    // MARK: Changes

    /// Reads what the node can run, for the sheet that adds a plugin.
    public func loadCatalog() async {
        do {
            catalog = .list(try await source.plugins().plugins)
        } catch where DeskStore.isCancelled(error) {
            // Left as it was.
        } catch {
            catalog = .failed(DeskStore.reason(error))
        }
    }

    /// The plugins the sheet that adds one lists, once the node has said what it can run: none before that.
    public var attachable: [PluginEntry] {
        guard case .list(let plugins) = catalog else { return [] }
        return PanelRules.attachable(plugins)
    }

    /// The settings a plugin describes, once the node has said what it can run: none before that, and none for a plugin it does not list.
    public func specs(of plugin: String) -> [SettingSpec] {
        guard case .list(let plugins) = catalog else { return [] }
        return plugins.first { $0.id == plugin }?.settings ?? []
    }

    /// Attaches a plugin to a unit with the plugin's own defaults, and reads the unit's panels and the org's marks again. Answers what went wrong, or `nil`.
    public func attach(org: String, unit: String, plugin: String) async -> String? {
        await change(org: org, unit: unit, head: Ja.Plugins.addFailed) {
            _ = try await self.source.attachPlugin(org: org, unit: unit, plugin: plugin, input: PluginAttachInput())
        }
    }

    /// Saves what the owner changed of a plugin on a unit (the attachment is sent again, as `PluginSettingsDraft` makes it), and reads the unit's panels and the org's marks again.
    /// Answers what went wrong, or `nil`.
    public func save(org: String, unit: String, plugin: String, draft: PluginSettingsDraft) async -> String? {
        await change(org: org, unit: unit, head: Ja.Plugins.saveFailed) {
            _ = try await self.source.attachPlugin(org: org, unit: unit, plugin: plugin, input: draft.input)
        }
    }

    /// Detaches a plugin from the unit it is attached to. Answers what went wrong, or `nil`.
    public func detach(org: String, unit: String, plugin: String) async -> String? {
        await change(org: org, unit: unit, head: Ja.Plugins.detachFailed) {
            try await self.source.detachPlugin(org: org, unit: unit, plugin: plugin)
        }
    }

    private func change(org: String, unit: String, head: String, _ write: () async throws -> Void) async -> String? {
        do {
            try await write()
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            return Ja.Desk.signInEnded
        } catch {
            return Ja.Plugins.failed(head, because: WriteFailure.tail(of: error))
        }
        await refresh(org: org, unit: unit)
        await refresh(org: org)
        await loadCatalog()
        return nil
    }
}
