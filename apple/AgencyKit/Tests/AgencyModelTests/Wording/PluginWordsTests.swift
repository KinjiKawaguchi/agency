@testable import AgencyModel
import Foundation
import Testing

@Suite("Plugin words")
struct PluginWordsTests {
    @Test("the words of the rules and of the mark are the web's")
    func rulesAndMark() throws {
        typealias W = Ja.Plugins
        let web = try WebWords.named("unitPlugins")
        let differences = web.mismatches([
            ("rules.title", [], W.rulesTitle), ("rules.scope", [], W.rulesScope),
            ("rules.states.kept", [], W.kept), ("rules.states.broken", [], W.broken), ("rules.states.off", [], W.noLimit), ("rules.states.unknown", [], W.notRead),
            ("rules.now", ["5 件"], W.now("5 件")), ("rules.limit", ["0 件"], W.limit("0 件")), ("rules.noLimit", [], W.noLimitGiven),
            ("rules.value.count", ["5"], W.count("5")), ("rules.value.percent", ["5"], W.percent("5")), ("rules.value.seconds", ["5"], W.seconds("5")),
            ("mark.title", [], W.markTitle), ("mark.label", [], W.markLabel),
        ])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the duration units are the web's")
    func durations() throws {
        let units = try WebWords.named("durationUnits")
        #expect(units.entries["minute"]?.template == Ja.Plugins.minute)
        #expect(units.entries["hour"]?.template == Ja.Plugins.hour)
        #expect(units.entries["day"]?.template == Ja.Plugins.day)
    }

    @Test("the words of the panels and of the sheets are those of the web's panel pull request, kept here until they are on main")
    func panelsAndSheets() {
        typealias W = Ja.Plugins
        #expect(W.from("App") == "App に付いています")
        #expect(W.unread == "読めません" && W.kind == "プラグイン")
        #expect(W.add == "＋ プラグインを足す" && W.addTitle == "プラグインを足す" && W.confirmAdd == "足す" && W.cancel == "やめる")
        #expect(W.addIn("App") == "App に付けます。下の単位にも出ます。")
        #expect(W.taken("リポジトリの状態") == "リポジトリの状態（付いています）")
        #expect(W.addFailed == "プラグインを足せませんでした。" && W.detach == "外す" && W.detachFailed == "プラグインを外せませんでした。")
    }
}
