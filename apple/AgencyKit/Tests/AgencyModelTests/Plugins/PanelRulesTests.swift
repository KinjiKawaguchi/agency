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

    @Test("the parts are drawn only for an answer the panel has: current or stale, never waiting or unreadable, whatever else the node sent")
    func partsShown() throws {
        #expect(try PanelRules.partsShown(of: panel(state: "ok")).count == 1)
        #expect(try PanelRules.partsShown(of: panel(state: "stale")).count == 1)
        #expect(try PanelRules.partsShown(of: panel(state: "waiting")).isEmpty)
        #expect(try PanelRules.partsShown(of: panel(state: "unreadable", reason: "failed")).isEmpty)
        #expect(try PanelRules.partsShown(of: panel(state: "paused")).isEmpty)
    }

    @Test("a panel attached to another unit is a reference of the one shown")
    func reference() throws {
        #expect(try PanelRules.isReference(panel(unit: "oss"), in: "oss-team"))
        #expect(try !PanelRules.isReference(panel(unit: "oss"), in: "oss"))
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
        let above = try panel(unit: "oss", rules: "[\(rule("c", state: "unknown"))]", label: "Above")
        let kept = PanelRules.rulesToKeep([near, above], in: "dev")
        #expect(kept.map(\.rule.rule) == ["a", "b", "c"])
        #expect(kept.map(\.standing) == [.kept, .broken, .unknown])
        #expect(kept.map(\.isReference) == [false, false, true])
        #expect(kept.map(\.attachedTo) == ["dev", "dev", "oss"])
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

    @Test("what a panel says in the place of its answer, and nothing for a current one")
    func notices() throws {
        let zone = try #require(TimeZone(identifier: "Asia/Tokyo"))
        let time = Date(timeIntervalSince1970: 1_796_559_000)
        #expect(PanelRules.notice(for: .waiting, in: zone) == ["最初の読み取りを待っています。"])
        #expect(PanelRules.notice(for: .ok(readAt: time), in: zone).isEmpty)
        #expect(PanelRules.notice(for: .stale(readAt: time), in: zone) == ["読めた最後の答えです（12/6 21:10）。今の数字ではありません。", "次の読み取りで、もう一度読みます。"])
        #expect(PanelRules.notice(for: .stale(readAt: nil), in: zone).first == "読めた最後の答えです。今の数字ではありません。")
        #expect(PanelRules.notice(for: .unreadable(.timedOut), in: zone) == ["読み取りが時間内に終わりませんでした。"])
        #expect(PanelRules.notice(for: .unreadable(.failed), in: zone) == ["読み取りに失敗しました。"])
        #expect(PanelRules.notice(for: .unreadable(.badAnswer), in: zone) == ["プラグインの答えを読めませんでした。"])
        #expect(PanelRules.notice(for: .unreadable(.keyMissing), in: zone) == ["外のサービスの鍵が、このノードにありません。", "ノードに鍵を入れると、読めます。"])
        #expect(PanelRules.notice(for: .unreadable(.settingsChanged), in: zone) == ["プラグインの設定項目が変わったため、読んでいません。", "「設定」から付け直してください。"])
        #expect(PanelRules.notice(for: .unreadable(nil), in: zone) == ["読めません。"])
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
    private func rule(_ state: String, unit: String = "count", measure: String? = "2", limit: String? = "1") throws -> PanelRule {
        let figures = (measure.map { #","measure":"\#($0)""# } ?? "") + (limit.map { #","limit":"\#($0)""# } ?? "")
        return try JSONDecoder().decode(PanelRule.self, from: Data(#"{"rule":"r","label":"R","kind":"atMost","unit":"\#(unit)","state":"\#(state)"\#(figures)}"#.utf8))
    }

    @Test("a figure is said in its rule's unit: a count in 件, a percentage with %, a time in days, hours, minutes or seconds, a figure that is no number as it came")
    func figureUnits() {
        #expect(PanelRules.figure("0", unit: "count") == "0 件")
        #expect(PanelRules.figure("62.5", unit: "percent") == "62.5%")
        #expect(PanelRules.figure("0.4", unit: "ratio") == "0.4")
        #expect(PanelRules.figure("17107200", unit: "seconds") == "198 日")
        #expect(PanelRules.figure("604800", unit: "seconds") == "7 日")
        #expect(PanelRules.figure("5400", unit: "seconds") == "1.5 時間")
        #expect(PanelRules.figure("120", unit: "seconds") == "2 分")
        #expect(PanelRules.figure("45", unit: "seconds") == "45 秒")
        #expect(PanelRules.figure("soon", unit: "seconds") == "soon")
        #expect(PanelRules.figure("3", unit: "dozens") == "3")
    }

    @Test("the line of figures is the node's: now and limit where it gave both, 'no limit' for an off rule, and nothing for one it could not read")
    func line() throws {
        #expect(try PanelRules.figures(of: rule("broken")) == "いま 2 件 · 上限 1 件")
        #expect(try PanelRules.figures(of: rule("ok", measure: "0", limit: "0")) == "いま 0 件 · 上限 0 件")
        #expect(try PanelRules.figures(of: rule("off", measure: nil, limit: nil)) == "上限がありません")
        #expect(try PanelRules.figures(of: rule("unknown", measure: nil, limit: "1")) == nil)
        #expect(try PanelRules.figures(of: rule("unknown", measure: "9", limit: "1")) == nil)
        #expect(try PanelRules.figures(of: rule("ok", measure: nil, limit: "1")) == nil)
    }

    @Test("how often a panel reads, in the largest whole unit")
    func every() {
        #expect(Ja.Plugins.every(seconds: 300) == "5 分ごと")
        #expect(Ja.Plugins.every(seconds: 3_600) == "1 時間ごと")
        #expect(Ja.Plugins.every(seconds: 7_200) == "2 時間ごと")
        #expect(Ja.Plugins.every(seconds: 86_400) == "1 日ごと")
        #expect(Ja.Plugins.every(seconds: 5_400) == "90 分ごと")
        #expect(Ja.Plugins.meta(reads: "R", every: "1 時間ごと", attachedTo: nil) == "プラグイン · R · 1 時間ごと")
        #expect(Ja.Plugins.meta(reads: "R", every: "1 時間ごと", attachedTo: "OSS") == "プラグイン · R · 1 時間ごと · OSSに付いています")
    }
}
