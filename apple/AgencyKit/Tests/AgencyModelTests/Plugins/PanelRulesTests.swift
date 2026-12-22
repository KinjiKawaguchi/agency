import AgencyAPI
import Foundation
import Testing
@testable import AgencyModel

@Suite("What a unit's plugins say")
struct PanelRulesTests {
    private func panel(state: String = "ok", reason: String? = nil, unit: String = "dev", readAt: String? = "2026-12-06T12:10:00Z", rules: String = "[]", parts: String = #"[{"type":"text","text":"x"}]"#, label: String = "Check") throws -> Panel {
        let reasonMember = reason.map { #","reason":"\#($0)""# } ?? ""
        let readMember = readAt.map { #","readAt":"\#($0)""# } ?? ""
        let text = #"{"plugin":"check","label":"\#(label)","reads":"r","unit":"\#(unit)","everySeconds":3600,"state":"\#(state)"\#(reasonMember)\#(readMember),"parts":\#(parts),"rules":\#(rules)}"#
        return try JSONDecoder().decode(Panel.self, from: Data(text.utf8))
    }

    private func rule(_ id: String, state: String) -> String {
        #"{"rule":"\#(id)","label":"Rule \#(id)","kind":"atMost","unit":"count","state":"\#(state)"}"#
    }

    @Test("a panel's standing is the node's state, a stale answer carries its time, and a state or a reason it does not know is never current")
    func standing() throws {
        let time = Date(timeIntervalSince1970: 1_796_559_000)
        #expect(try PanelRules.standing(of: panel(state: "waiting", readAt: nil)) == .waiting)
        #expect(try PanelRules.standing(of: panel(state: "ok", readAt: "2026-12-06T12:10:00Z")) == .ok(readAt: time))
        #expect(try PanelRules.standing(of: panel(state: "stale", readAt: "2026-12-06T12:10:00Z")) == .stale(readAt: time))
        #expect(try PanelRules.standing(of: panel(state: "unreadable", reason: "keyMissing", readAt: nil)) == .unreadable(.keyMissing))
        #expect(try PanelRules.standing(of: panel(state: "unreadable", reason: "elsewhere", readAt: nil)) == .unreadable(nil))
        #expect(try PanelRules.standing(of: panel(state: "unreadable", readAt: nil)) == .unreadable(nil))
        #expect(try PanelRules.standing(of: panel(state: "paused", readAt: nil)) == .unreadable(nil))
        #expect(try PanelRules.standing(of: panel(state: "stale", readAt: "last tuesday")) == .stale(readAt: nil))
    }

    @Test("every reason the node gives reads as itself", arguments: [
        ("timedOut", PanelRules.ReadFailure.timedOut), ("failed", .failed), ("badAnswer", .badAnswer), ("keyMissing", .keyMissing), ("settingsChanged", .settingsChanged),
    ])
    func reasons(word: String, failure: PanelRules.ReadFailure) throws {
        #expect(try PanelRules.standing(of: panel(state: "unreadable", reason: word, readAt: nil)) == .unreadable(failure))
    }

    @Test("the parts are drawn for a current answer and for the last good one: never for one that is waiting or cannot be read, whatever else the node sent")
    func partsShown() throws {
        #expect(try PanelRules.partsShown(of: panel(state: "ok")).count == 1)
        #expect(try PanelRules.partsShown(of: panel(state: "stale")).count == 1)
        #expect(try PanelRules.partsShown(of: panel(state: "waiting")).isEmpty)
        #expect(try PanelRules.partsShown(of: panel(state: "unreadable", reason: "failed")).isEmpty)
        #expect(try PanelRules.partsShown(of: panel(state: "paused")).isEmpty)
    }

    @Test("a panel's body is bars while the first read has not ended, the parts of a current answer, those of the last good one with its time, and why it cannot be read")
    func body() throws {
        #expect(try PanelRules.body(of: panel(state: "waiting", readAt: nil)) == .waiting)
        guard case .parts(let parts) = try PanelRules.body(of: panel(state: "ok")) else { Issue.record("no parts"); return }
        #expect(parts.count == 1)
        #expect(try PanelRules.body(of: panel(state: "stale")) == .stale(readAt: Date(timeIntervalSince1970: 1_796_559_000), parts: parts))
        #expect(try PanelRules.body(of: panel(state: "stale", readAt: nil)) == .stale(readAt: nil, parts: parts))
        #expect(try PanelRules.body(of: panel(state: "unreadable", reason: "keyMissing", readAt: nil)) == .unread(.keyMissing))
        #expect(try PanelRules.body(of: panel(state: "unreadable", reason: "elsewhere", readAt: nil)) == .unread(nil))
        #expect(try PanelRules.body(of: panel(state: "paused", readAt: nil)) == .unread(nil))
    }

    @Test("a panel attached to another unit is a reference of the one shown")
    func reference() throws {
        #expect(try PanelRules.isReference(panel(unit: "app"), in: "app-team"))
        #expect(try !PanelRules.isReference(panel(unit: "app"), in: "app"))
    }

    @Test("a rule is kept only when the node says ok: unknown is never kept, nor a word this release does not know")
    func ruleStanding() throws {
        let rules = [("ok", PanelRules.RuleStanding.kept), ("broken", .broken), ("off", .off), ("unknown", .unknown), ("soft", .unknown)]
        for (word, standing) in rules {
            let one = try panel(rules: "[\(rule("r", state: word))]").rules[0]
            #expect(PanelRules.standing(of: one) == standing, "\(word)")
        }
    }

    @Test("the rules of a unit are in the node's order, each with its plugin and where it is attached")
    func rulesToKeep() throws {
        let near = try panel(unit: "dev", rules: "[\(rule("a", state: "ok")),\(rule("b", state: "broken"))]", label: "Near")
        let above = try panel(unit: "app", rules: "[\(rule("c", state: "unknown"))]", label: "Above")
        let kept = PanelRules.rulesToKeep([near, above], in: "dev")
        #expect(kept.map(\.rule.rule) == ["a", "b", "c"])
        #expect(kept.map(\.standing) == [.kept, .broken, .unknown])
        #expect(kept.map(\.isReference) == [false, false, true])
        #expect(kept.map(\.attachedTo) == ["dev", "dev", "app"])
        #expect(kept.map(\.pluginLabel) == ["Near", "Near", "Above"])
        #expect(PanelRules.rulesToKeep([], in: "dev").isEmpty)
    }

    @Test("a unit is marked exactly when the node says so: never by a count of broken rules, never when `marked` is left out")
    func markedUnits() throws {
        let org = try JSONDecoder().decode(OrgPlugins.self, from: Data(#"""
        {"org":"acme","attachments":[
          {"unit":"a","plugin":"p","state":"ok","broken":3,"unknown":0,"marked":true},
          {"unit":"b","plugin":"p","state":"ok","broken":3,"unknown":0,"marked":false},
          {"unit":"c","plugin":"p","state":"ok","broken":3,"unknown":0},
          {"unit":"d","plugin":"p","state":"unreadable","broken":0,"unknown":2,"marked":false},
          {"unit":"e","plugin":"q","state":"ok","broken":1,"unknown":0,"marked":true}]}
        """#.utf8))
        #expect(PanelRules.markedUnits(org) == ["a", "e"])
    }

    @Test("the word of a rule's standing: unknown is never said as kept")
    func ruleWords() {
        #expect(PanelRules.word(for: .kept) == "守れています")
        #expect(PanelRules.word(for: .broken) == "守れていません")
        #expect(PanelRules.word(for: .off) == "決めていません")
        #expect(PanelRules.word(for: .unknown) == "読めていません")
    }
}

@Suite("The figures of a rule")
struct RuleFiguresTests {
    private func rule(_ state: String, kind: String = "atMost", unit: String = "count", measure: String? = "2", limit: String? = "1") throws -> PanelRule {
        let figures = (measure.map { #","measure":"\#($0)""# } ?? "") + (limit.map { #","limit":"\#($0)""# } ?? "")
        return try JSONDecoder().decode(PanelRule.self, from: Data(#"{"rule":"r","label":"R","kind":"\#(kind)","unit":"\#(unit)","state":"\#(state)"\#(figures)}"#.utf8))
    }

    @Test("a figure is said in its rule's unit as the web says it: seconds under a minute, then the duration units, a count in 件, a percentage with %, a figure that is no number as it came")
    func figureUnits() {
        #expect(PanelRules.figureText(unit: "seconds", value: "2.4") == "2.4 秒")
        #expect(PanelRules.figureText(unit: "seconds", value: String(198 * 86_400)) == "198日")
        #expect(PanelRules.figureText(unit: "seconds", value: "604800") == "7日")
        #expect(PanelRules.figureText(unit: "seconds", value: "5400") == "1.5時間")
        #expect(PanelRules.figureText(unit: "seconds", value: "3000") == "50分")
        #expect(PanelRules.figureText(unit: "seconds", value: "3599") == "60分")
        #expect(PanelRules.figureText(unit: "seconds", value: "120") == "2分")
        #expect(PanelRules.figureText(unit: "seconds", value: "7200") == "2時間")
        #expect(PanelRules.figureText(unit: "seconds", value: "9000") == "2.5時間")
        #expect(PanelRules.figureText(unit: "seconds", value: "129600") == "36時間")
        #expect(PanelRules.figureText(unit: "seconds", value: "172800") == "2日")
        #expect(PanelRules.figureText(unit: "seconds", value: "216000") == "2.5日")
        #expect(PanelRules.figureText(unit: "seconds", value: "59") == "59 秒")
        #expect(PanelRules.figureText(unit: "seconds", value: "60") == "1分")
        #expect(PanelRules.figureText(unit: "seconds", value: "3600") == "1時間")
        #expect(PanelRules.figureText(unit: "seconds", value: "9216") == "2.6時間")
        #expect(PanelRules.figureText(unit: "seconds", value: "") == "0 秒")
        #expect(PanelRules.figureText(unit: "seconds", value: "-30") == "-30 秒")
        #expect(PanelRules.figureText(unit: "seconds", value: "0") == "0 秒")
        #expect(PanelRules.figureText(unit: "seconds", value: "soon") == "soon")
        #expect(PanelRules.figureText(unit: "seconds", value: "inf") == "inf")
        #expect(PanelRules.figureText(unit: "count", value: "5") == "5 件")
        #expect(PanelRules.figureText(unit: "percent", value: "62.5") == "62.5%")
        #expect(PanelRules.figureText(unit: "ratio", value: "0.4") == "0.4")
        #expect(PanelRules.figureText(unit: "dozens", value: "3") == "3")
    }

    @Test("the figures are the node's: the measure where it gave one and the limit where there is one, 'no limit' for an off rule without one, and no measure made up for a rule not read")
    func figures() throws {
        #expect(try PanelRules.figures(of: rule("broken")) == ["いま 2 件", "上限 1 件"])
        #expect(try PanelRules.figures(of: rule("ok", measure: "0", limit: "0")) == ["いま 0 件", "上限 0 件"])
        #expect(try PanelRules.figures(of: rule("off", measure: "5", limit: nil)) == ["いま 5 件", "上限がありません"])
        #expect(try PanelRules.figures(of: rule("off", measure: nil, limit: nil)) == ["上限がありません"])
        #expect(try PanelRules.figures(of: rule("unknown", measure: nil, limit: "1")) == ["上限 1 件"])
        #expect(try PanelRules.figures(of: rule("ok", measure: "3", limit: nil)) == ["いま 3 件"])
        #expect(try PanelRules.figures(of: rule("unknown", measure: nil, limit: nil)).isEmpty)
    }

    @Test("the limit of a maximum is 上限 and the limit of a minimum is 下限; a kind this release does not know shows no limit, for its direction is not known")
    func limitByKind() throws {
        #expect(try PanelRules.figures(of: rule("ok", kind: "atMost", measure: "5", limit: "10")) == ["いま 5 件", "上限 10 件"])
        #expect(try PanelRules.figures(of: rule("ok", kind: "atLeast", measure: "18", limit: "10")) == ["いま 18 件", "下限 10 件"])
        #expect(try PanelRules.figures(of: rule("off", kind: "atMost", measure: "5", limit: nil)) == ["いま 5 件", "上限がありません"])
        #expect(try PanelRules.figures(of: rule("off", kind: "atLeast", measure: "5", limit: nil)) == ["いま 5 件", "下限がありません"])
        #expect(try PanelRules.figures(of: rule("ok", kind: "between", measure: "5", limit: "10")) == ["いま 5 件"])
        #expect(try PanelRules.figures(of: rule("off", kind: "between", measure: "5", limit: nil)) == ["いま 5 件"])
    }

    @Test("how often a panel reads, in the unit that says it exactly: whole days, then whole hours, then whole minutes, and seconds for the rest")
    func every() {
        #expect(Ja.Plugins.every(seconds: 300) == "5 分ごと")
        #expect(Ja.Plugins.every(seconds: 3_600) == "1 時間ごと")
        #expect(Ja.Plugins.every(seconds: 7_200) == "2 時間ごと")
        #expect(Ja.Plugins.every(seconds: 86_400) == "1 日ごと")
        #expect(Ja.Plugins.every(seconds: 5_400) == "90 分ごと")
        #expect(Ja.Plugins.every(seconds: 90) == "90 秒ごと")
        #expect(Ja.Plugins.every(seconds: 301) == "301 秒ごと")
        #expect(Ja.Plugins.meta(reads: "R", every: "1 時間ごと", attachedTo: nil) == "プラグイン · R · 1 時間ごと")
        #expect(Ja.Plugins.meta(reads: "R", every: "1 時間ごと", attachedTo: "App") == "プラグイン · R · 1 時間ごと · App に付いています")
    }

    @Test("the rules of a panel are one line, joined by a full stop")
    func rulesLine() {
        #expect(Ja.Plugins.rulesLine(["A を 0 件にする", "B をためない"]) == "守る決まり: A を 0 件にする。B をためない。")
        #expect(Ja.Plugins.rulesLine(["A"]) == "守る決まり: A。")
    }

    @Test("a plugin is offered to attach only when it is on and every setting it takes has a default")
    func attachable() throws {
        func entry(_ id: String, isOn: Bool, settings: String) throws -> PluginEntry {
            try JSONDecoder().decode(PluginEntry.self, from: Data(#"{"id":"\#(id)","label":"L","reads":"r","isOn":\#(isOn),"settings":\#(settings),"attachedTo":[]}"#.utf8))
        }
        let listed = try [
            entry("none", isOn: true, settings: "[]"),
            entry("defaults", isOn: true, settings: #"[{"name":"a","label":"A","kind":"text","default":"x"},{"name":"b","label":"B","kind":"integer","default":0}]"#),
            entry("needs", isOn: true, settings: #"[{"name":"a","label":"A","kind":"text","default":"x"},{"name":"b","label":"B","kind":"lines"}]"#),
            entry("null", isOn: true, settings: #"[{"name":"a","label":"A","kind":"text","default":null}]"#),
            entry("off", isOn: false, settings: "[]"),
        ]
        #expect(PanelRules.attachable(listed).map(\.id) == ["none", "defaults"])
    }

    @Test("what breaks a rule is drawn only for a rule the node says is broken, and only when it named some; the line says when the node counts more than the names")
    func beyondOfARule() throws {
        func one(_ state: String, _ beyond: String?) throws -> PanelRules.RuleToKeep {
            let member = beyond.map { #","beyond":\#($0)"# } ?? ""
            let rule = try JSONDecoder().decode(PanelRule.self, from: Data(#"{"rule":"r","label":"R","kind":"atMost","unit":"count","state":"\#(state)","measure":"4","limit":"1"\#(member)}"#.utf8))
            return PanelRules.RuleToKeep(plugin: "p", pluginLabel: "P", attachedTo: "u", isReference: false, rule: rule, standing: PanelRules.standing(of: rule))
        }
        let names = #"{"count":2,"items":["a","b"]}"#
        #expect(try PanelRules.beyond(of: one("broken", names)) == Beyond(count: 2, items: ["a", "b"]))
        #expect(try PanelRules.beyond(of: one("ok", names)) == nil, "a rule that is kept names nothing, whatever else the node sent")
        #expect(try PanelRules.beyond(of: one("unknown", names)) == nil)
        #expect(try PanelRules.beyond(of: one("broken", #"{"count":3,"items":[]}"#)) == nil, "no names: only the state's word")
        #expect(try PanelRules.beyond(of: one("broken", nil)) == nil)
        #expect(PanelRules.beyondLine(Beyond(count: 2, items: ["a", "b"])) == "守れていない: a、b")
        #expect(PanelRules.beyondLine(Beyond(count: 14, items: ["a", "b"])) == "守れていない: a、b、ほか 12 つ")
        #expect(PanelRules.beyondLine(Beyond(count: 1, items: ["a", "b"])) == "守れていない: a、b", "a count below the names does not make a negative")
        #expect(Ja.Plugins.beyondCount(12) == "12 つ")
    }
}
