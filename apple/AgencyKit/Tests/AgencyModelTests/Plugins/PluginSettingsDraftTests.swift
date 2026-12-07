@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The settings of a plugin on a unit")
struct PluginSettingsDraftTests {
    private func panel(unit: String = "dev", every: Int = 3_600, held: String = #","onBroken":["mark"],"limits":[{"rule":"slow","limit":"4"}],"settings":{"url":"https://example.com"}"#) throws -> Panel {
        try JSONDecoder().decode(Panel.self, from: Data(#"{"plugin":"p","label":"P","reads":"r","unit":"\#(unit)","everySeconds":\#(every),"state":"ok","parts":[],"rules":[{"rule":"slow","label":"S","kind":"atMost","unit":"seconds","state":"ok","limit":"2"}]\#(held)}"#.utf8))
    }

    @Test("the sheet is offered for a panel of the unit's own attachment that gave it back, and for no other")
    func offered() throws {
        #expect(try PluginSettingsDraft(panel: panel(), in: "dev") != nil)
        #expect(try PluginSettingsDraft(panel: panel(unit: "above"), in: "dev") == nil, "attached to a unit above: nothing below changes it")
        #expect(try PluginSettingsDraft(panel: panel(held: ""), in: "dev") == nil, "an older node gives nothing back, and a save would drop what it holds")
        #expect(try PluginSettingsDraft(panel: panel(held: #","onBroken":["mark"]"#), in: "dev") == nil, "without the limits a save would drop them")
        #expect(try PluginSettingsDraft(panel: panel(held: #","onBroken":[],"limits":[]"#), in: "dev") != nil, "a plugin with keys gives no settings back, and is still offered its interval and its mark")
    }

    @Test("the intervals are the mock's two, and the current one besides when it is neither")
    func intervals() throws {
        #expect(try PluginSettingsDraft(panel: panel(every: 3_600), in: "dev")?.intervals == [3_600, 86_400])
        #expect(try PluginSettingsDraft(panel: panel(every: 86_400), in: "dev")?.intervals == [3_600, 86_400])
        #expect(try PluginSettingsDraft(panel: panel(every: 900), in: "dev")?.intervals == [900, 3_600, 86_400])
        #expect(try PluginSettingsDraft(panel: panel(every: 172_800), in: "dev")?.intervals == [3_600, 86_400, 172_800])
    }

    @Test("a save sends the node's own limits and settings as they came, never a limit in force, and the interval and the mark as chosen")
    func input() throws {
        var draft = try #require(PluginSettingsDraft(panel: panel(), in: "dev"))
        #expect(draft.marks && draft.everySeconds == 3_600)
        #expect(draft.input == PluginAttachInput(settings: ["url": .text("https://example.com")], limits: [RuleLimit(rule: "slow", limit: "4")], onBroken: ["mark"], everySeconds: 3_600))
        draft.everySeconds = 86_400
        draft.marks = false
        #expect(draft.input == PluginAttachInput(settings: ["url": .text("https://example.com")], limits: [RuleLimit(rule: "slow", limit: "4")], onBroken: [], everySeconds: 86_400))
    }

    @Test("a plugin with keys sends no settings, an owner with no limits sends none, and a word of onBroken this release does not know is kept")
    func holds() throws {
        var draft = try #require(PluginSettingsDraft(panel: panel(held: #","onBroken":["notify","mark"],"limits":[]"#), in: "dev"))
        #expect(draft.input.settings == nil && draft.input.limits == [])
        draft.marks = false
        #expect(draft.input.onBroken == ["notify"])
        draft.marks = true
        #expect(draft.input.onBroken == ["mark", "notify"])
    }
}
