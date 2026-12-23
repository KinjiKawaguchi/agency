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
    private func twoRules(held: String) throws -> Panel {
        try JSONDecoder().decode(Panel.self, from: Data(#"{"plugin":"p","label":"P","reads":"r","unit":"dev","everySeconds":3600,"state":"ok","parts":[],"rules":[{"rule":"slow","label":"S","kind":"atMost","unit":"seconds","state":"ok","limit":"7200"},{"rule":"cover","label":"C","kind":"atLeast","unit":"percent","state":"ok","limit":"95"},{"rule":"odd","label":"O","kind":"between","unit":"count","state":"ok","limit":"3"}],"onBroken":[],"limits":\#(held)}"#.utf8))
    }

    @Test("a limit typed is sent in the rule's unit, one removed is dropped, one the sheet cannot set stays as held, and one set where there was none comes last")
    func limitsChange() throws {
        var draft = try #require(PluginSettingsDraft(panel: twoRules(held: #"[{"rule":"slow","limit":"7200"},{"rule":"odd","limit":"3"}]"#), in: "dev"))
        #expect(draft.rules.map(\.rule) == ["slow", "cover"], "a rule of a kind this release does not know is not offered")
        #expect(draft.rules[0].entry == "2" && draft.rules[0].duration == .hour, "7200 seconds is shown as 2 hours")
        #expect(draft.input.limits == [RuleLimit(rule: "slow", limit: "7200"), RuleLimit(rule: "odd", limit: "3")], "a field left as it was sends what was held")
        draft.rules[0].entry = "3"
        draft.rules[1].entry = "99.50"
        #expect(draft.input.limits == [RuleLimit(rule: "slow", limit: "10800"), RuleLimit(rule: "odd", limit: "3"), RuleLimit(rule: "cover", limit: "99.5")])
        draft.rules[0].entry = ""
        #expect(draft.input.limits == [RuleLimit(rule: "odd", limit: "3"), RuleLimit(rule: "cover", limit: "99.5")], "emptied: the owner's limit is gone")
    }

    @Test("a limit that is not taken stops the save, and what is held is not touched meanwhile")
    func limitProblem() throws {
        var draft = try #require(PluginSettingsDraft(panel: twoRules(held: #"[{"rule":"cover","limit":"90"}]"#), in: "dev"))
        #expect(draft.canSave)
        draft.rules[1].entry = "ninety"
        #expect(!draft.canSave && draft.rules[1].problem == .notANumber)
        #expect(draft.input.limits == [RuleLimit(rule: "cover", limit: "90")])
        draft.rules[1].entry = "90"
        #expect(draft.canSave)
        #expect(draft.input.limits == [RuleLimit(rule: "cover", limit: "90")])
    }

    @Test("a rule with no limit of the owner's shows the plugin's own as what stands, and none once the owner has one")
    func standing() throws {
        let none = try #require(PluginSettingsDraft(panel: twoRules(held: "[]"), in: "dev"))
        #expect(none.rules.map(\.standing) == ["7200", "95"])
        #expect(none.rules.map(\.hasEntry) == [false, false])
        let own = try #require(PluginSettingsDraft(panel: twoRules(held: #"[{"rule":"cover","limit":"90"}]"#), in: "dev"))
        #expect(own.rules.map(\.standing) == ["7200", nil])
        #expect(own.rules.map(\.hasEntry) == [false, true])
    }
    @Test("a limit the node holds that the sheet could not type back (a duration too long for its exact work) is sent as held while its field is left alone, and is not a problem")
    func heldBeyondTyping() throws {
        var draft = try #require(PluginSettingsDraft(panel: panel(held: #","onBroken":[],"limits":[{"rule":"slow","limit":"123456789"}]"#), in: "dev"))
        #expect(draft.rules[0].entry == "123456789" && draft.rules[0].duration == .second)
        #expect(draft.canSave && draft.rules[0].problem == nil)
        #expect(draft.input.limits == [RuleLimit(rule: "slow", limit: "123456789")])
        draft.rules[0].entry = "123456789"
        #expect(draft.input.limits == [RuleLimit(rule: "slow", limit: "123456789")], "typing back what stood is leaving it")
        draft.rules[0].entry = "12345678"
        #expect(!draft.canSave && draft.rules[0].problem == .outOfRange)
    }
    private func specs() throws -> [SettingSpec] {
        try JSONDecoder().decode([SettingSpec].self, from: Data(#"[{"name":"url","label":"URL","kind":"url"},{"name":"skip","label":"Skip","kind":"lines"},{"name":"weight","label":"Weight","kind":"choice","choices":["high","all"],"default":"high"},{"name":"odd","label":"Odd","kind":"colour"}]"#.utf8))
    }

    @Test("a setting typed is sent with the others as held, one emptied is dropped so that the plugin's default applies, and a setting with no field stays as held")
    func settingsChange() throws {
        let held = #","onBroken":[],"limits":[],"settings":{"url":"https://example.com","skip":["a"],"odd":"keep"}"#
        var draft = try #require(PluginSettingsDraft(panel: panel(held: held), in: "dev", specs: specs()))
        #expect(draft.settings.map(\.name) == ["url", "skip", "weight"], "a kind this release does not know has no field")
        #expect(draft.input.settings == ["url": .text("https://example.com"), "skip": .lines(["a"]), "odd": .text("keep")], "untouched: as held")
        draft.settings[0].entry = "https://example.org"
        draft.settings[1].entry = "a\nb"
        draft.settings[2].entry = "all"
        #expect(draft.input.settings == ["url": .text("https://example.org"), "skip": .lines(["a", "b"]), "weight": .text("all"), "odd": .text("keep")])
        draft.settings[1].entry = ""
        draft.settings[2].entry = ""
        #expect(draft.input.settings == ["url": .text("https://example.org"), "odd": .text("keep")])
    }

    @Test("a setting that is not taken stops the save and sends what was held; a plugin that uses keys, or one not yet described, has no fields and sends no settings")
    func settingsProblem() throws {
        let held = #","onBroken":[],"limits":[],"settings":{"url":"https://example.com"}"#
        var draft = try #require(PluginSettingsDraft(panel: panel(held: held), in: "dev", specs: specs()))
        draft.settings[0].entry = "http://example.com"
        #expect(!draft.canSave && draft.settings[0].problem == .notAURL)
        #expect(draft.input.settings == ["url": .text("https://example.com")])
        let keyed = try #require(PluginSettingsDraft(panel: panel(held: #","onBroken":[],"limits":[]"#), in: "dev", specs: specs()))
        #expect(keyed.settings.isEmpty && keyed.input.settings == nil)
        #expect(try #require(PluginSettingsDraft(panel: panel(held: held), in: "dev")).settings.isEmpty)
    }

    @Test("the sheet says when the plugin changed its settings since the attachment was made")
    func settingsChanged() throws {
        let changed = try JSONDecoder().decode(Panel.self, from: Data(#"{"plugin":"p","label":"P","reads":"r","unit":"dev","everySeconds":3600,"state":"unreadable","reason":"settingsChanged","parts":[],"rules":[],"onBroken":[],"limits":[]}"#.utf8))
        #expect(PluginSettingsDraft(panel: changed, in: "dev")?.settingsChanged == true)
        #expect(try PluginSettingsDraft(panel: panel(), in: "dev")?.settingsChanged == false)
    }
    @Test("what a broken rule does is sent as chosen: the mark, the notice and the request in a fixed order, and a word this release does not know kept")
    func onBrokenChosen() throws {
        var draft = try #require(PluginSettingsDraft(panel: panel(held: #","onBroken":["future","request"],"limits":[]"#), in: "dev", offersActions: true))
        #expect(!draft.marks && !draft.notifies && draft.requests && draft.offersActions)
        #expect(draft.input.onBroken == ["request", "future"])
        draft.marks = true
        draft.notifies = true
        draft.requests = false
        #expect(draft.input.onBroken == ["mark", "notify", "future"])
        draft.marks = false
        draft.notifies = false
        #expect(draft.input.onBroken == ["future"])
    }

    @Test("a node that does not list ruleActions is offered neither, and a notice or a request held is sent as it was")
    func onBrokenNotOffered() throws {
        let draft = try #require(PluginSettingsDraft(panel: panel(held: #","onBroken":["notify"],"limits":[]"#), in: "dev"))
        #expect(!draft.offersActions && draft.notifies && !draft.requests)
        #expect(draft.input.onBroken == ["notify"])
    }
}
