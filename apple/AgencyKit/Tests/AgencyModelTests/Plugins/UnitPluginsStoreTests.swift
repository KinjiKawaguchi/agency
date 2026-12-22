@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakePlugins: UnitPluginsSource, @unchecked Sendable {
    private let lock = NSLock()
    var capabilities: [String] = ["plugins"]
    var orgOutcome: Result<OrgPlugins, any Error> = .failure(NodeError.http(status: 500, message: nil))
    var unitOutcome: Result<UnitPlugins, any Error> = .failure(NodeError.http(status: 500, message: nil))
    var listOutcome: Result<PluginList, any Error> = .failure(NodeError.http(status: 500, message: nil))
    var writeOutcome: Result<Void, any Error> = .success(())
    private(set) var orgReads = 0
    private(set) var unitReads = 0
    private(set) var attached: [String] = []
    private(set) var detached: [String] = []
    private(set) var inputs: [PluginAttachInput] = []

    func about() async throws -> About { About(capabilities: lock.withLock { capabilities }) }
    func plugins() async throws -> PluginList { try lock.withLock { try listOutcome.get() } }
    func orgPlugins(org: String) async throws -> OrgPlugins { try lock.withLock { orgReads += 1; return try orgOutcome.get() } }
    func unitPlugins(org: String, unit: String) async throws -> UnitPlugins { try lock.withLock { unitReads += 1; return try unitOutcome.get() } }

    func attachPlugin(org: String, unit: String, plugin: String, input: PluginAttachInput) async throws -> PluginAttachment {
        try lock.withLock {
            try writeOutcome.get()
            attached.append("\(org)/\(unit)/\(plugin)")
            inputs.append(input)
            return try JSONDecoder().decode(PluginAttachment.self, from: Data(#"{"org":"\#(org)","unit":"\#(unit)","plugin":"\#(plugin)","settings":{},"limits":[],"onBroken":[],"everySeconds":3600}"#.utf8))
        }
    }

    func detachPlugin(org: String, unit: String, plugin: String) async throws {
        try lock.withLock {
            try writeOutcome.get()
            detached.append("\(org)/\(unit)/\(plugin)")
        }
    }
}

@MainActor
@Suite("The plugins of an org's units")
struct UnitPluginsStoreTests {
    private static func org(marked: [String]) -> OrgPlugins {
        let rows = ["a", "b", "c"].map { unit in #"{"unit":"\#(unit)","plugin":"p","state":"ok","broken":1,"unknown":0,"marked":\#(marked.contains(unit))}"# }
        return try! JSONDecoder().decode(OrgPlugins.self, from: Data(#"{"org":"acme","attachments":[\#(rows.joined(separator: ","))]}"#.utf8))
    }

    private static func unit(_ id: String = "dev", plugin: String = "p") -> UnitPlugins {
        let panel = #"{"plugin":"\#(plugin)","label":"Check","reads":"r","unit":"\#(id)","everySeconds":3600,"state":"ok","parts":[],"rules":[{"rule":"r1","label":"R","kind":"atMost","unit":"count","state":"broken","measure":"2","limit":"1"}]}"#
        return try! JSONDecoder().decode(UnitPlugins.self, from: Data(#"{"org":"acme","unit":"\#(id)","panels":[\#(panel)]}"#.utf8))
    }

    @Test("until the node has answered a unit's frame is awaited; then it holds the panels, and its rules are the node's")
    func read() async {
        let source = FakePlugins()
        let store = UnitPluginsStore(source: source)
        #expect(store.body(of: "dev", in: "acme") == .loading && store.rules(of: "dev", in: "acme") == nil)
        source.unitOutcome = .success(Self.unit())
        await store.refresh(org: "acme", unit: "dev")
        guard case .panels(let panels) = store.body(of: "dev", in: "acme") else { Issue.record("not read"); return }
        #expect(panels.map(\.plugin) == ["p"])
        #expect(store.rules(of: "dev", in: "acme")?.map(\.standing) == [.broken])
        #expect(store.rules(of: "ops", in: "acme") == nil)
    }

    @Test("notify and request are offered only to a node that lists ruleActions, and not before it has answered")
    func ruleActions() async {
        let source = FakePlugins()
        let store = UnitPluginsStore(source: source)
        #expect(!store.offersRuleActions)
        source.unitOutcome = .success(Self.unit())
        await store.refresh(org: "acme", unit: "dev")
        #expect(!store.offersRuleActions, "a node that lists plugins and not ruleActions")
        source.capabilities = ["plugins", "ruleActions"]
        await store.refresh(org: "acme", unit: "dev")
        #expect(store.offersRuleActions)
        let other = UnitPluginsStore(source: source)
        source.orgOutcome = .success(Self.org(marked: []))
        await other.refresh(org: "acme")
        #expect(other.offersRuleActions, "the org's read says it as well")
    }

    @Test("the tree marks the units the node says are marked, and none before it has answered or where it left `marked` out")
    func marked() async {
        let source = FakePlugins()
        let store = UnitPluginsStore(source: source)
        #expect(store.markedUnits(of: "acme").isEmpty)
        source.orgOutcome = .success(Self.org(marked: ["a", "c"]))
        await store.refresh(org: "acme")
        #expect(store.markedUnits(of: "acme") == ["a", "c"])
        #expect(store.markedUnits(of: "elsewhere").isEmpty)
    }

    @Test("a node without the capability, and a refusal or an unknown org, have nothing to tell: nothing is drawn and the unit is not asked again")
    func nothingToTell() async {
        for refusal in [403, 404] {
            let source = FakePlugins()
            source.unitOutcome = .failure(NodeError.http(status: refusal, message: nil))
            let store = UnitPluginsStore(source: source)
            await store.refresh(org: "acme", unit: "dev")
            await store.refresh(org: "acme", unit: "dev")
            #expect(store.body(of: "dev", in: "acme") == .hidden && !store.isOffered(for: "dev", in: "acme"))
            #expect(source.unitReads == 1)
        }
        let old = FakePlugins()
        old.capabilities = ["budget"]
        let store = UnitPluginsStore(source: old)
        await store.refresh(org: "acme", unit: "dev")
        await store.refresh(org: "acme")
        #expect(store.body(of: "dev", in: "acme") == .hidden && old.unitReads == 0 && old.orgReads == 0)
        #expect(store.markedUnits(of: "acme").isEmpty)
    }

    @Test("a read that fails before any worked says why; one that fails after keeps what was read")
    func failure() async {
        let source = FakePlugins()
        source.unitOutcome = .failure(NodeError.http(status: 500, message: "down"))
        let store = UnitPluginsStore(source: source)
        await store.refresh(org: "acme", unit: "dev")
        #expect(store.body(of: "dev", in: "acme") == .failed("down"))
        source.unitOutcome = .success(Self.unit())
        await store.refresh(org: "acme", unit: "dev")
        source.unitOutcome = .failure(NodeError.http(status: 500, message: "down"))
        await store.refresh(org: "acme", unit: "dev")
        guard case .panels = store.body(of: "dev", in: "acme") else { Issue.record("what was read is gone"); return }
    }

    @Test("an ended sign-in is said as one, and the next read that works ends it")
    func signIn() async {
        let source = FakePlugins()
        source.unitOutcome = .failure(NodeError.sessionExpired)
        let store = UnitPluginsStore(source: source)
        await store.refresh(org: "acme", unit: "dev")
        #expect(store.body(of: "dev", in: "acme") == .signInEnded)
        source.unitOutcome = .success(Self.unit())
        await store.refresh(org: "acme", unit: "dev")
        #expect(store.body(of: "dev", in: "acme") != .signInEnded)
    }

    @Test("what can be attached is asked once the panels are read, and again after a change")
    func catalogFollowsPanels() async {
        let source = FakePlugins()
        source.unitOutcome = .success(Self.unit())
        source.orgOutcome = .success(Self.org(marked: []))
        source.listOutcome = .success(try! JSONDecoder().decode(PluginList.self, from: Data(#"{"plugins":[{"id":"a","label":"A","reads":"r","isOn":true,"settings":[],"attachedTo":[]}]}"#.utf8)))
        let store = UnitPluginsStore(source: source)
        #expect(store.attachable.isEmpty)
        await store.refresh(org: "acme", unit: "dev")
        #expect(store.attachable.map(\.id) == ["a"])
        source.listOutcome = .success(try! JSONDecoder().decode(PluginList.self, from: Data(#"{"plugins":[]}"#.utf8)))
        #expect(await store.attach(org: "acme", unit: "dev", plugin: "a") == nil)
        #expect(store.attachable.isEmpty)
    }

    @Test("a save sends the attachment again with what was chosen, reads the unit and the org again, and says what went wrong in the node's reasons")
    func save() async throws {
        let source = FakePlugins()
        source.unitOutcome = .success(Self.unit())
        source.orgOutcome = .success(Self.org(marked: []))
        let store = UnitPluginsStore(source: source)
        let panel = try JSONDecoder().decode(Panel.self, from: Data(#"{"plugin":"p","label":"P","reads":"r","unit":"dev","everySeconds":3600,"state":"ok","rules":[],"onBroken":["mark"],"limits":[{"rule":"r1","limit":"4"}],"settings":{"url":"https://example.com"}}"#.utf8))
        var draft = try #require(PluginSettingsDraft(panel: panel, in: "dev"))
        draft.everySeconds = 86_400
        draft.marks = false
        #expect(await store.save(org: "acme", unit: "dev", plugin: "p", draft: draft) == nil)
        #expect(source.attached == ["acme/dev/p"] && source.inputs == [draft.input])
        #expect(source.unitReads == 1 && source.orgReads == 1)
        source.writeOutcome = .failure(NodeError.http(status: 400, message: "a limit does not fit"))
        #expect(await store.save(org: "acme", unit: "dev", plugin: "p", draft: draft) == "プラグインの設定を保存できませんでした。" + WriteFailure.tail(status: 400, reason: "a limit does not fit"))
    }

    @Test("a panel is the unit's own and the same unit id of another org is another unit")
    func perOrg() async {
        let source = FakePlugins()
        source.unitOutcome = .success(Self.unit())
        let store = UnitPluginsStore(source: source)
        await store.refresh(org: "acme", unit: "dev")
        #expect(store.body(of: "dev", in: "other") == .loading)
    }

    @Test("an attach and a detach go to the node, and the unit's panels and the org's marks are read again")
    func changes() async {
        let source = FakePlugins()
        source.unitOutcome = .success(Self.unit())
        source.orgOutcome = .success(Self.org(marked: []))
        let store = UnitPluginsStore(source: source)
        #expect(await store.attach(org: "acme", unit: "dev", plugin: "p") == nil)
        #expect(await store.detach(org: "acme", unit: "dev", plugin: "p") == nil)
        #expect(source.attached == ["acme/dev/p"] && source.detached == ["acme/dev/p"])
        #expect(source.unitReads == 2 && source.orgReads == 2)
    }

    @Test("a change the node refuses says why and reads nothing again")
    func refusedChange() async {
        let source = FakePlugins()
        source.writeOutcome = .failure(NodeError.http(status: 400, message: "a setting does not fit"))
        let store = UnitPluginsStore(source: source)
        #expect(await store.attach(org: "acme", unit: "dev", plugin: "p") == "プラグインを足せませんでした。" + WriteFailure.tail(status: 400, reason: "a setting does not fit"))
        #expect(await store.detach(org: "acme", unit: "dev", plugin: "p") == "プラグインを外せませんでした。" + WriteFailure.tail(status: 400, reason: "a setting does not fit"))
        #expect(source.attached.isEmpty && source.detached.isEmpty && source.unitReads == 0)
        source.writeOutcome = .failure(NodeError.sessionExpired)
        #expect(await store.detach(org: "acme", unit: "dev", plugin: "p") == Ja.Desk.signInEnded)
        #expect(store.body(of: "dev", in: "acme") == .signInEnded)
    }

    @Test("the sheet that adds a plugin lists what the node can run, or says why it could not")
    func catalog() async {
        let source = FakePlugins()
        let store = UnitPluginsStore(source: source)
        #expect(store.catalog == .loading)
        await store.loadCatalog()
        #expect(store.catalog == .failed(DeskStore.reason(NodeError.http(status: 500, message: nil))))
        source.listOutcome = .success(try! JSONDecoder().decode(PluginList.self, from: Data(#"{"plugins":[{"id":"a","label":"A","reads":"r","isOn":true,"settings":[],"attachedTo":[]},{"id":"b","label":"B","reads":"r","isOn":true,"settings":[{"name":"x","label":"X","kind":"text"}],"attachedTo":[]}]}"#.utf8)))
        await store.loadCatalog()
        guard case .list(let plugins) = store.catalog else { Issue.record("no list"); return }
        #expect(plugins.map(\.id) == ["a", "b"])
        #expect(store.attachable.map(\.id) == ["a"])
    }
}
