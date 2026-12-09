import Foundation
import Testing

@testable import AgencyAPI
@testable import AgencyModel

private final class ScriptedPlugins: PluginsSettingsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var _about: Result<About, Error> = .success(About(capabilities: ["plugins"]))
    private var _list: Result<PluginList, Error> = .failure(NodeError.http(status: 500, message: nil))
    private var _switch: Result<PluginEntry, Error> = .failure(NodeError.http(status: 500, message: nil))
    private var _charts: [String: OrgChartAnswer] = [:]
    private var _asked: [String] = []
    private var _isHeld = false
    var asked: [String] { lock.withLock { _asked } }
    /// While held, a switch is asked and not answered.
    func hold(_ isHeld: Bool) { lock.withLock { _isHeld = isHeld } }
    private var isHeld: Bool { lock.withLock { _isHeld } }
    func about(_ result: Result<About, Error>) { lock.withLock { _about = result } }
    func list(_ result: Result<PluginList, Error>) { lock.withLock { _list = result } }
    func switched(_ result: Result<PluginEntry, Error>) { lock.withLock { _switch = result } }
    func chart(_ org: String, _ chart: OrgChartAnswer) { lock.withLock { _charts[org] = chart } }
    func about() async throws -> About { try lock.withLock { try _about.get() } }
    func plugins() async throws -> PluginList { try lock.withLock { _asked.append("list"); return try _list.get() } }
    func switchPlugin(plugin: String, isOn: Bool) async throws -> PluginEntry {
        lock.withLock { _asked.append("\(plugin):\(isOn)") }
        while isHeld { try await Task.sleep(nanoseconds: 1_000_000) }
        return try lock.withLock { try _switch.get() }
    }
    func orgChart(org: String) async throws -> OrgChartAnswer {
        try lock.withLock { _asked.append("chart:\(org)"); guard let chart = _charts[org] else { throw NodeError.http(status: 404, message: nil) }; return chart }
    }
}

@MainActor
@Suite("The plugins of the settings")
struct PluginsSettingsStoreTests {
    private func entry(_ id: String, isOn: Bool, attachedTo: [(String, String)] = []) throws -> PluginEntry {
        let units = attachedTo.map { #"{"org":"\#($0.0)","unit":"\#($0.1)"}"# }.joined(separator: ",")
        return try JSONDecoder().decode(PluginEntry.self, from: Data(#"{"id":"\#(id)","label":"Plugin \#(id)","reads":"reads \#(id)","isOn":\#(isOn),"settings":[],"attachedTo":[\#(units)]}"#.utf8))
    }

    private func list(_ entries: [PluginEntry]) throws -> Result<PluginList, Error> {
        let items = entries.map { entry in
            let units = entry.attachedTo.map { #"{"org":"\#($0.org)","unit":"\#($0.unit)"}"# }.joined(separator: ",")
            return #"{"id":"\#(entry.id)","label":"\#(entry.label)","reads":"\#(entry.reads)","isOn":\#(entry.isOn),"settings":[],"attachedTo":[\#(units)]}"#
        }
        return .success(try JSONDecoder().decode(PluginList.self, from: Data(#"{"plugins":[\#(items.joined(separator: ","))]}"#.utf8)))
    }

    private func chart(_ org: String, label: String, units: [(String, String)]) -> OrgChartAnswer {
        OrgChartAnswer(org: org, label: label, version: 1, units: units.map { ChartUnit(id: $0.0, label: $0.1, holds: ChartHolds(people: 0, agents: 0)) }, members: [], shape: 2)
    }

    private func failure(_ status: Int) -> Error { NodeError.http(status: status, message: nil) }

    @Test("the row is offered when the node lists plugins to the viewer, and not when it does not list the capability or refuses or does not serve the list")
    func offered() async throws {
        let source = ScriptedPlugins()
        source.list(try list([entry("a", isOn: true)]))
        let store = PluginsSettingsStore(source: source)
        #expect(!store.isOffered, "nothing is offered before the node has answered")
        await store.refresh()
        #expect(store.isOffered && store.reading?.whole?.plugins.map(\.id) == ["a"])
        source.about(.success(About(capabilities: [])))
        await store.refresh()
        #expect(!store.isOffered, "a node that does not list plugins")
        for status in [403, 404] {
            source.about(.success(About(capabilities: ["plugins"])))
            source.list(.failure(failure(status)))
            let refused = PluginsSettingsStore(source: source)
            await refused.refresh()
            #expect(!refused.isOffered, "\(status) is left out with no word")
        }
    }

    @Test("a plugin that is on is listed apart from the ones that are off, and the row counts the ones that are on")
    func onAndOff() async throws {
        let source = ScriptedPlugins()
        source.list(try list([entry("a", isOn: true), entry("b", isOn: false), entry("c", isOn: true)]))
        let store = PluginsSettingsStore(source: source)
        #expect(SettingsPlugins(store) == .unsaid)
        await store.refresh()
        #expect(store.reading?.whole?.isOn.map(\.id) == ["a", "c"] && store.reading?.whole?.isOff.map(\.id) == ["b"])
        #expect(SettingsPlugins(store) == .on(2) && SettingsPlugins(store).text == "入れてある 2 つ")
        #expect(SettingsPlugins(nil) == .unsaid)
    }

    @Test("the units a plugin is attached to are named by their orgs' charts, by the id where no chart names them, and with the org's name where there is more than one org")
    func unitNames() async throws {
        let source = ScriptedPlugins()
        source.list(try list([entry("a", isOn: true, attachedTo: [("acme", "oss"), ("acme", "gone"), ("lab", "x")])]))
        source.chart("acme", chart("acme", label: "Acme", units: [("oss", "OSS")]))
        let store = PluginsSettingsStore(source: source)
        await store.refresh()
        let names = try #require(store.reading?.whole?.names)
        #expect(names.label(of: UnitRef(org: "acme", unit: "oss"), withOrg: false) == "OSS")
        #expect(names.label(of: UnitRef(org: "acme", unit: "gone"), withOrg: false) == "gone")
        #expect(names.label(of: UnitRef(org: "acme", unit: "oss"), withOrg: true) == "Acme / OSS")
        #expect(names.label(of: UnitRef(org: "lab", unit: "x"), withOrg: true) == "lab / x", "a chart that cannot be read leaves the ids")
        #expect(source.asked.filter { $0.hasPrefix("chart:") } == ["chart:acme", "chart:lab"])
    }

    @Test("a switch takes the node's answer in the place of the entry, once at a time for a plugin")
    func switching() async throws {
        let source = ScriptedPlugins()
        let before = try entry("b", isOn: false)
        source.list(try list([entry("a", isOn: true), before]))
        source.switched(.success(try entry("b", isOn: true)))
        let store = PluginsSettingsStore(source: source)
        await store.refresh()
        await store.turn(before, on: true)
        #expect(source.asked.contains("b:true"))
        #expect(store.reading?.whole?.isOn.map(\.id) == ["a", "b"] && store.pending.isEmpty && store.failures.isEmpty)
        #expect(SettingsPlugins(store) == .on(2))
    }

    @Test("a plugin whose switch is asked and not answered is not asked again, and is pending meanwhile")
    func oneAtATime() async throws {
        let source = ScriptedPlugins()
        let off = try entry("b", isOn: false)
        source.list(try list([off]))
        source.switched(.success(try entry("b", isOn: true)))
        let store = PluginsSettingsStore(source: source)
        await store.refresh()
        source.hold(true)
        let first = Task { await store.turn(off, on: true) }
        while !store.pending.contains("b") { await Task.yield() }
        // The second press is not waited for while the first is held: a store that asked again would wait with it.
        let second = Task { await store.turn(off, on: true) }
        for _ in 0..<200 { await Task.yield() }
        source.hold(false)
        await first.value
        await second.value
        #expect(source.asked.filter { $0 == "b:true" }.count == 1 && store.pending.isEmpty)
    }

    @Test("a switch that fails says its kind and leaves the entry as it was; the kind is the web's")
    func switchFailures() async throws {
        let source = ScriptedPlugins()
        let off = try entry("b", isOn: false)
        source.list(try list([off]))
        let store = PluginsSettingsStore(source: source)
        await store.refresh()
        let cases: [(Error, PluginSwitchFailure)] = [
            (failure(403), .refused), (failure(400), .refused), (failure(503), .couldNotAnswer), (failure(500), .couldNotAnswer), (NodeError.sessionExpired, .refused),
            (NodeError.unreadable("x"), .couldNotAnswer), (URLError(.notConnectedToInternet), .unreachable),
        ]
        for (error, kind) in cases {
            source.switched(.failure(error))
            await store.turn(off, on: true)
            #expect(store.failures["b"] == kind, "\(error)")
            #expect(store.reading?.whole?.isOff.map(\.id) == ["b"])
        }
        source.switched(.success(try entry("b", isOn: true)))
        await store.turn(off, on: true)
        #expect(store.failures["b"] == nil, "a later switch that works clears the sentence")
    }

    @Test("a plugin the node no longer has makes the list read again, with no sentence")
    func gone() async throws {
        let source = ScriptedPlugins()
        let off = try entry("b", isOn: false)
        source.list(try list([off]))
        let store = PluginsSettingsStore(source: source)
        await store.refresh()
        source.switched(.failure(failure(404)))
        source.list(try list([]))
        await store.turn(off, on: true)
        #expect(store.reading?.whole?.plugins.isEmpty == true && store.failures.isEmpty)
    }

    @Test("a failed read is unreadable, and a later failed read keeps what was shown")
    func readFailures() async throws {
        let source = ScriptedPlugins()
        source.list(.failure(failure(503)))
        let store = PluginsSettingsStore(source: source)
        await store.refresh()
        #expect(store.isOffered && store.reading == .unreadable(failures: [ReadFailure(why: PluginsSettingsStore.noReason)]) && SettingsPlugins(store) == .unreadable)
        source.list(try list([entry("a", isOn: true)]))
        await store.refresh()
        source.list(.failure(failure(503)))
        await store.refresh()
        #expect(store.reading?.whole?.plugins.map(\.id) == ["a"], "what is on screen stays")
    }

    @Test("a key is read as the node says it, and `keys` left out is that the keys cannot be read")
    func keys() throws {
        let one = try JSONDecoder().decode(PluginEntry.self, from: Data(#"{"id":"k","label":"K","reads":"r","isOn":true,"settings":[],"attachedTo":[],"keys":[{"name":"TOKEN","isSet":false}]}"#.utf8))
        #expect(one.keys?.first?.isSet == false)
        #expect(try entry("n", isOn: true).keys == nil)
    }
}
