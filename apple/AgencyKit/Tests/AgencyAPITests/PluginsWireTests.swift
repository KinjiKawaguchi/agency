import Foundation
import Testing
@testable import AgencyAPI

@Suite("A node's plugins on the wire")
struct PluginsWireTests {
    private func sample(_ key: String) throws -> Data {
        let all = try JSONSerialization.jsonObject(with: Fixtures.sample("plugins")) as? [String: Any] ?? [:]
        return try JSONSerialization.data(withJSONObject: all[key] as Any)
    }

    private func decode<Answer: Decodable>(_ type: Answer.Type, _ text: String) throws -> Answer {
        try JSONDecoder().decode(type, from: Data(text.utf8))
    }

    @Test("the node's own sample reads: the list, an org's attachments and a unit's panels")
    func sampleReads() throws {
        let list = try JSONDecoder().decode(PluginList.self, from: sample("list"))
        #expect(list.plugins.map(\.id) == ["uptime", "deps", "release-date"])
        #expect(list.plugins.map(\.isOn) == [true, false, false])
        #expect(list.plugins[0].attachedTo == [UnitRef(org: "acme", unit: "app")])
        #expect(list.plugins[1].keys?.map(\.isSet) == [true])
        #expect(list.plugins[2].keys == nil)

        let org = try JSONDecoder().decode(OrgPlugins.self, from: sample("org"))
        #expect(org.attachments.map(\.marked) == [true, false])
        #expect(org.attachments.map(\.state) == [.ok, .unreadable])

        let unit = try JSONDecoder().decode(UnitPlugins.self, from: sample("unit"))
        #expect(unit.panels.map(\.state) == [.ok, .unreadable])
        #expect(unit.panels[0].parts.count == 1)
        #expect(unit.panels[0].onBroken == ["mark"] && unit.panels[0].limits == [] && unit.panels[0].settings == ["url": .text("https://status.example.com")])
        #expect(unit.panels[1].onBroken == nil && unit.panels[1].limits == nil && unit.panels[1].settings == nil, "a panel with no attachment of its own gives none back")
        #expect(unit.panels[1].reason == .settingsChanged)
        #expect(unit.panels[1].parts.isEmpty)
    }

    @Test("a measure and a limit stay the node's decimal text, and a rule that was not read has no measure")
    func figuresStayText() throws {
        let unit = try JSONDecoder().decode(UnitPlugins.self, from: sample("unit"))
        let read = unit.panels[0].rules[0]
        #expect(read.measure == "2.4" && read.limit == "2" && read.state == .broken)
        #expect(unit.panels[1].rules[0].measure == nil)
    }

    @Test("a state or a reason this release does not know is kept as it came, never taken for another")
    func unknownWords() throws {
        #expect(try decode(PanelState.self, #""paused""#) == .unknown("paused"))
        #expect(try decode(UnreadableReason.self, #""offline""#) == .unknown("offline"))
        #expect(try decode(RuleState.self, #""soft""#) == .other("soft"))
        #expect(try decode(PanelState.self, #""stale""#) == .stale)
    }

    @Test("a hidden character in a name or a line of what a plugin reads is a ? from the moment it is read")
    func printable() throws {
        let panel = try decode(Panel.self, #"{"plugin":"p","label":"A\u0007B","reads":"C\u001bD","unit":"u","everySeconds":3600,"state":"waiting","rules":[{"rule":"r","label":"E\u0000F","kind":"atMost","unit":"count","state":"off"}]}"#)
        #expect(panel.label == "A?B" && panel.reads == "C?D" && panel.rules[0].label == "E?F")
    }

    @Test("a panel's parts: one of a type this release does not know is left out, and so is a mock")
    func partsLeftOut() throws {
        let panel = try decode(Panel.self, #"""
        {"plugin":"p","label":"L","reads":"R","unit":"u","everySeconds":3600,"state":"ok","readAt":"2026-12-03T10:00:00Z",
         "parts":[{"type":"text","text":"one"},{"type":"hologram","text":"x"},{"type":"mock","title":"M","html":"<p>x</p>","fallback":"f"},{"type":"text","text":"two"}],"rules":[]}
        """#)
        #expect(panel.parts.count == 2)
    }

    @Test("a panel without the members the node always gives is no panel", arguments: [
        #"{"label":"L","reads":"R","unit":"u","everySeconds":1,"state":"ok","rules":[]}"#,
        #"{"plugin":"p","label":"L","reads":"R","unit":"u","state":"ok","rules":[]}"#,
        #"{"plugin":"p","label":"L","reads":"R","unit":"u","everySeconds":1,"rules":[]}"#,
        #"{"plugin":"p","label":"L","reads":"R","unit":"u","everySeconds":1,"state":"ok"}"#,
        #"{"plugin":"p","label":"L","reads":"R","unit":"u","everySeconds":"1","state":"ok","rules":[]}"#,
    ])
    func malformedPanel(text: String) {
        #expect(throws: (any Error).self) { try decode(Panel.self, text) }
    }

    @Test("a plugin of the list that does not read is left out and the others stay; a list that is not a list fails")
    func lenientList() throws {
        let one = #"{"id":"a","label":"A","reads":"r","isOn":true,"settings":[],"attachedTo":[]}"#
        let broken = #"{"id":"b","label":"B","reads":"r","settings":[],"attachedTo":[]}"#
        let unreadSetting = #"{"id":"c","label":"C","reads":"r","isOn":true,"settings":[{"name":"x"}],"attachedTo":[]}"#
        let noSettings = #"{"id":"d","label":"D","reads":"r","isOn":true,"attachedTo":[]}"#
        #expect(try decode(PluginList.self, #"{"plugins":[\#(one),\#(broken),\#(unreadSetting),\#(noSettings),\#(one)]}"#).plugins.count == 2)
        #expect(throws: (any Error).self) { try decode(PluginList.self, #"{"plugins":{}}"#) }
        #expect(throws: (any Error).self) { try decode(PluginList.self, #"{}"#) }
    }

    @Test("a setting says whether the plugin has a default for it, and a plugin says whether it is attached to a unit")
    func settingsAndAttachment() throws {
        let entry = try decode(PluginEntry.self, #"""
        {"id":"p","label":"P","reads":"r","isOn":true,"attachedTo":[{"org":"acme","unit":"dev"}],
         "settings":[{"name":"a","label":"A","kind":"text","default":"x"},{"name":"b","label":"B","kind":"lines"},{"name":"c","label":"C","kind":"integer","default":null},{"name":"d","label":"D","kind":"integer","default":0}]}
        """#)
        #expect(entry.settings.map(\.hasDefault) == [true, false, false, true])
        #expect(entry.isAttached(to: "dev", in: "acme"))
        #expect(!entry.isAttached(to: "ops", in: "acme") && !entry.isAttached(to: "dev", in: "other"))
    }

    @Test("an attachment of an org marks nothing when `marked` is left out")
    func markedLeftOut() throws {
        let org = try decode(OrgPlugins.self, #"{"org":"acme","attachments":[{"unit":"u","plugin":"p","state":"ok","broken":2,"unknown":0}]}"#)
        #expect(org.attachments[0].marked == nil)
    }

    @Test("the plugins routes are the owner's reads, an attach is a PUT with the write token and the body names only what is set, and a detach is a DELETE")
    func routes() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("GET /api/plugins", json(#"{"plugins":[]}"#)),
            ("GET /api/orgs/acme/plugins", json(#"{"org":"acme","attachments":[]}"#)),
            ("GET /api/orgs/acme/units/dev/plugins?lang=ja", json(#"{"org":"acme","unit":"dev","panels":[]}"#)),
            ("PUT /api/orgs/acme/units/dev/plugins/uptime", json(#"{"org":"acme","unit":"dev","plugin":"uptime","settings":{"url":"https://example.com"},"limits":[{"rule":"slow","limit":"2"}],"onBroken":["mark"],"everySeconds":3600}"#)),
            ("DELETE /api/orgs/acme/units/dev/plugins/uptime", HTTPResponse(status: 204, body: Data())),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        #expect(try await client.plugins().plugins.isEmpty)
        #expect(try await client.orgPlugins(org: "acme").attachments.isEmpty)
        #expect(try await client.unitPlugins(org: "acme", unit: "dev").panels.isEmpty)
        let input = PluginAttachInput(settings: ["url": .text("https://example.com")], limits: [RuleLimit(rule: "slow", limit: "2")], onBroken: ["mark"], everySeconds: 3600)
        let attached = try await client.attachPlugin(org: "acme", unit: "dev", plugin: "uptime", input: input)
        #expect(attached.limits == [RuleLimit(rule: "slow", limit: "2")] && attached.settings["url"] == .text("https://example.com"))
        try await client.detachPlugin(org: "acme", unit: "dev", plugin: "uptime")

        let reads = transport.requests.filter { $0.method == "GET" && $0.path != "/api/session" }
        #expect(reads.allSatisfy { $0.headers["x-agency-token"] == nil })
        let writes = transport.requests.filter { $0.method == "PUT" || $0.method == "DELETE" }
        #expect(writes.allSatisfy { $0.headers["x-agency-token"] == "w-1" })
        #expect(writes.map { $0.body.flatMap { String(data: $0, encoding: .utf8) } } == [#"{"everySeconds":3600,"limits":[{"limit":"2","rule":"slow"}],"onBroken":["mark"],"settings":{"url":"https://example.com"}}"#, nil])
    }

    @Test("an attach with nothing set sends an empty body, and a limit is text, never a JSON number")
    func attachBody() async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("PUT /api/orgs/acme/units/dev/plugins/p", json(#"{"org":"acme","unit":"dev","plugin":"p","settings":{},"limits":[],"onBroken":[],"everySeconds":3600}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        _ = try await client.attachPlugin(org: "acme", unit: "dev", plugin: "p", input: PluginAttachInput())
        #expect(transport.requests.last?.body.flatMap { String(data: $0, encoding: .utf8) } == "{}")
    }

    @Test("an id with a slash or a space is one path segment, never two")
    func segments() async throws {
        let transport = ScriptedTransport([
            ("GET /api/orgs/a%2Fb/units/c%20d/plugins?lang=ja", json(#"{"org":"a/b","unit":"c d","panels":[]}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        _ = try await client.unitPlugins(org: "a/b", unit: "c d")
        #expect(transport.requests.last?.path == "/api/orgs/a%2Fb/units/c%20d/plugins?lang=ja")
    }

    @Test("an answer for another org or unit is no answer to this one")
    func otherUnit() async throws {
        let transport = ScriptedTransport([
            ("GET /api/orgs/acme/units/dev/plugins?lang=ja", json(#"{"org":"acme","unit":"ops","panels":[]}"#)),
            ("GET /api/orgs/acme/plugins", json(#"{"org":"other","attachments":[]}"#)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        await #expect(throws: NodeError.self) { try await client.unitPlugins(org: "acme", unit: "dev") }
        await #expect(throws: NodeError.self) { try await client.orgPlugins(org: "acme") }
    }

    @Test("the answer of an attach for another unit or plugin is no answer to this attach", arguments: [
        #"{"org":"acme","unit":"dev","plugin":"other","settings":{},"limits":[],"onBroken":[],"everySeconds":3600}"#,
        #"{"org":"acme","unit":"ops","plugin":"p","settings":{},"limits":[],"onBroken":[],"everySeconds":3600}"#,
        #"{"org":"elsewhere","unit":"dev","plugin":"p","settings":{},"limits":[],"onBroken":[],"everySeconds":3600}"#,
    ])
    func otherAttachment(answer: String) async throws {
        let transport = ScriptedTransport([
            ("GET /api/session", json(#"{"writeToken":"w-1","now":"2026-11-24T12:00:00Z"}"#)),
            ("PUT /api/orgs/acme/units/dev/plugins/p", json(answer)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        await #expect(throws: NodeError.self) { try await client.attachPlugin(org: "acme", unit: "dev", plugin: "p", input: PluginAttachInput()) }
    }

    @Test("the capability `plugins` is a word of the node's `about`")
    func capability() throws {
        #expect(About.Capability(rawValue: "plugins") != nil)
    }

    @Test("what breaks a rule is the node's count and the names of the first, left out when the node gave none")
    func beyond() throws {
        let broken = try decode(PanelRule.self, #"{"rule":"a","label":"A","kind":"atMost","unit":"count","state":"broken","measure":"4","limit":"1","beyond":{"count":12,"items":["acme-py","acme-js"]}}"#)
        #expect(broken.beyond == Beyond(count: 12, items: ["acme-py", "acme-js"]))
        let plain = try decode(PanelRule.self, #"{"rule":"a","label":"A","kind":"atMost","unit":"count","state":"ok"}"#)
        #expect(plain.beyond == nil)
        #expect(throws: (any Error).self) { try decode(PanelRule.self, #"{"rule":"a","label":"A","kind":"atMost","unit":"count","state":"broken","beyond":{"count":"many","items":[]}}"#) }
    }

    @Test("the unit's panels are asked in the language of the screens, and no other plugin read carries one")
    func askedInTheViewersLanguage() async throws {
        let unitText = #"{"org":"acme","unit":"app","panels":[]}"#
        let orgText = #"{"org":"acme","attachments":[]}"#
        let listText = #"{"plugins":[]}"#
        let transport = ScriptedTransport([
            ("GET /api/orgs/acme/units/app/plugins?lang=ja", json(unitText)), ("GET /api/orgs/acme/units/app/plugins?lang=en", json(unitText)),
            ("GET /api/orgs/acme/plugins", json(orgText)), ("GET /api/plugins", json(listText)),
        ])
        let client = NodeClient(transport: transport, accessToken: { "access-jwt" })
        _ = try await client.unitPlugins(org: "acme", unit: "app")
        _ = try await client.unitPlugins(org: "acme", unit: "app", language: .english)
        _ = try await client.orgPlugins(org: "acme")
        _ = try await client.plugins()
        #expect(transport.requests.map(\.path) == ["/api/orgs/acme/units/app/plugins?lang=ja", "/api/orgs/acme/units/app/plugins?lang=en", "/api/orgs/acme/plugins", "/api/plugins"])
    }
}
