@testable import AgencyModel
import Foundation
import Testing

@Suite("Plugin words")
struct PluginWordsTests {
    @Test("the words of the rules and of the mark are the web's")
    func rulesAndMark() throws {
        typealias W = Ja.Plugins
        let web = try WebWords.named("unitPlugins")
        let differences = try web.mismatches([
            ("rules.title", [], W.rulesTitle), ("rules.scope", [], W.rulesScope),
            ("rules.states.kept", [], W.kept), ("rules.states.broken", [], W.broken), ("rules.states.off", [], W.noLimit), ("rules.states.unknown", [], W.notRead),
            ("rules.now", ["5 件"], W.now("5 件")), ("rules.limit.atMost", ["0 件"], W.limit("0 件")), ("rules.limit.atLeast", ["0 件"], W.minimum("0 件")),
            ("rules.noLimit.atMost", [], W.noLimitGiven), ("rules.noLimit.atLeast", [], W.noMinimumGiven),
            // The names of what breaks a rule are the web's; their count is not: the mock says it as "N つ" at the right end, where the web says 全部で N 件 under the names.
            ("rules.beyond.label", [], W.beyondLabel), ("rules.beyond.separator", [], W.beyondSeparator),
            ("rules.value.count", ["5"], W.count("5")), ("rules.value.percent", ["5"], W.percent("5")), ("rules.value.seconds", ["5"], W.seconds("5")),
        ]) + WebWords.named("orgUnits").mismatches([("brokenRule.title", [], W.markTitle), ("brokenRule.label", [], W.markLabel)])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("what a panel says of an answer that is old or cannot be read is the web's, a sentence for each reason")
    func panel() throws {
        typealias W = Ja.Plugins
        let web = try WebWords.named("unitPlugins")
        let differences = web.mismatches([
            ("panel.uncounted.nothingToCount", [], W.gap(.nothingToCount)), ("panel.uncounted.countedElsewhere", [], W.gap(.countedElsewhere)),
            ("panel.uncounted.noTeamOrRepository", [], W.gap(.noTeamOrRepository)), ("panel.uncounted.sharedRepository", [], W.gap(.sharedRepository)),
            ("panel.unread", [], W.unread), ("panel.stale", ["12月6日 21:10"], W.stale(readAt: "12月6日 21:10")), ("panel.staleUndated", [], W.staleUndated),
            ("panel.reasons.timedOut", [], W.unread(because: .timedOut)), ("panel.reasons.failed", [], W.unread(because: .failed)),
            ("panel.reasons.badAnswer", [], W.unread(because: .badAnswer)), ("panel.reasons.keyMissing", [], W.unread(because: .keyMissing)),
            ("panel.reasons.settingsChanged", [], W.unread(because: .settingsChanged)),
        ])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
        #expect(W.unread(because: nil) == W.unread)
    }

    @Test("the duration units are the web's")
    func durations() throws {
        let units = try WebWords.named("durationUnits")
        #expect(units.entries["minute"]?.template == Ja.Plugins.minute)
        #expect(units.entries["hour"]?.template == Ja.Plugins.hour)
        #expect(units.entries["day"]?.template == Ja.Plugins.day)
    }

    @Test("the words of a plugin's settings are the owner's mock (the web has no such sheet yet)")
    func settings() {
        typealias W = Ja.Plugins
        #expect(W.settings == "設定" && W.settingsTitle("リポジトリの状態") == "リポジトリの状態の設定")
        #expect(W.intervalLabel == "読む間隔" && W.onBrokenLabel == "決まりを守れないとき" && W.markOption == "組織の木で、チームに印を付ける")
        #expect(W.notifyOption == "通知する" && W.requestOption == "インボックスにリクエストを出す")
        #expect(W.requestNote == "リクエストはエージェントのチームのビューに入り、そのチームのエージェントと、そのビューを読むノードが見ます。見えるのは、組織のチームが決まりを守れていないことといつからかだけで、どの決まりかと数字は見えません。")
        #expect(W.save == "保存する" && W.cancel == "やめる" && W.saveFailed == "プラグインの設定を保存できませんでした。")
        #expect(W.every(seconds: 3_600) == "1 時間ごと" && W.every(seconds: 86_400) == "1 日ごと")
    }

    @Test("the words of the panels and of the sheets are the web's")
    func panelsAndSheets() throws {
        typealias W = Ja.Plugins
        let web = try WebWords.named("unitPlugins")
        let differences = web.mismatches([
            ("from", ["App"], W.from("App")),
            ("panel.kind", [], W.kind), ("panel.unread", [], W.unread),
            ("panel.every.seconds", ["90"], "\(90) 秒ごと"), ("panel.every.minutes", ["5"], W.every(seconds: 300)), ("panel.every.hours", ["2"], W.every(seconds: 7_200)), ("panel.every.days", ["3"], W.every(seconds: 259_200)),
            ("attach.add", [], W.add), ("attach.title", [], W.addTitle), ("attach.scope", ["App"], W.addIn("App")), ("attach.taken", ["P"], W.taken("P")),
            ("attach.submit", [], W.confirmAdd), ("attach.cancel", [], W.cancel), ("attach.failed", [], W.addFailed),
            ("attach.detach", [], W.detach), ("attach.detachFailed", [], W.detachFailed),
        ])
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
        // The web joins the rules' names with a full stop inside the template.
        let rules = try #require(web.entries["panel.rules"]?.template.replacingOccurrences(of: "${labels.join('。')}", with: "A。B"))
        #expect(W.rulesLine(["A", "B"]) == rules)
        #expect(W.every(seconds: 90) == "90 秒ごと")
    }
}
