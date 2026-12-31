import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The results tab of a unit's page")
struct UnitResultsTests {
    private static let from = "2026-09-01"
    private static let until = "2026-11-29"

    private func row(unit: String = "count", goodWhen: String = "higher", before: Double? = nil, points: [(String, Double)]) throws -> UnitResults.Row {
        let card = KpiCard(series: try OutcomeSamples.series(unit: unit, goodWhen: goodWhen, before: before, points: points), until: Self.until)
        return UnitResults.Row(card: card, from: Self.from, until: Self.until)
    }

    private func answered(_ cards: [KpiCard]) -> OrgOutcomes {
        OrgOutcomes(id: "acme", label: "Acme", from: Self.from, until: Self.until, cards: cards, readings: .lines([]))
    }

    private func card(_ points: [(String, Double)], before: Double? = nil) throws -> KpiCard {
        KpiCard(series: try OutcomeSamples.series(unit: "count", before: before, points: points), until: Self.until)
    }

    @Test("a number of the period is its latest value and the day it was entered, in the web's words")
    func latest() throws {
        let row = try row(points: [("2026-11-01", 3), ("2026-11-20", 7)])
        #expect(row.figure == .latest(value: "7", entered: Ja.Outcomes.lastEntered("11月20日")))
    }

    @Test("a KPI never entered says so and shows no number, never a 0")
    func never() throws {
        let row = try row(points: [])
        #expect(row.figure == .never)
        #expect(row.trend == .none)
    }

    @Test("a KPI with a number only before the period says that, with the last number and its day")
    func older() throws {
        let row = try row(before: 5, points: [])
        #expect(row.figure == .older(lastNumber: Ja.Outcomes.lastNumber("5", day: "10月31日")))
        #expect(row.trend == .none)
    }

    @Test("numbers that are all zero or above are drawn as a chart from zero")
    func chart() throws {
        let row = try row(points: [("2026-11-01", 3), ("2026-11-20", 7)])
        guard case .chart(let layout) = row.trend else { Issue.record("not a chart: \(row.trend)"); return }
        #expect(layout.spots.count == 2)
        #expect(layout.spots.allSatisfy { $0.y > 0 }, "a chart with a zero floor puts no number on the floor")
    }

    @Test("a series with any negative number is listed by day and value instead, as the web does")
    func listed() throws {
        let row = try row(points: [("2026-11-01", -3), ("2026-11-20", 7)])
        #expect(row.trend == .list([.init(day: "11月1日", value: "-3"), .init(day: "11月20日", value: "7")]))
    }

    @Test("a KPI says why its plugin has no number, beside its last one; a failed read comes first, and a word this app does not know says nothing",
          arguments: [
            ((true, nil), "プラグイン: 読めません"), ((false, nil), nil), ((nil, nil), nil),
            ((nil, "nothingToCount"), "プラグイン: 数える対象がありません"), ((nil, "countedElsewhere"), "プラグイン: 別のノードで数えています"),
            ((nil, "noTeamOrRepository"), "プラグイン: 付いているチームに、数える対象のエージェントのチームもリポジトリもありません"),
            ((nil, "sharedRepository"), "プラグイン: リポジトリを共有しているため、数えられません"),
            ((true, "countedElsewhere"), "プラグイン: 読めません"), ((nil, "unread"), nil), ((nil, "somethingElse"), nil),
          ] as [((Bool?, String?), String?)])
    func sourceGap(said: (Bool?, String?), words: String?) throws {
        let series = try OutcomeSamples.series(unit: "count", unread: said.0, uncounted: said.1, points: [("2026-11-20", 7)])
        let row = UnitResults.Row(card: KpiCard(series: series, until: Self.until), from: Self.from, until: Self.until)
        #expect(row.sourceGap == words)
        #expect(row.figure == .latest(value: "7", entered: Ja.Outcomes.lastEntered("11月20日")))
    }

    @Test("a KPI says which way is better when the node says, and nothing when it does not")
    func betterWhen() throws {
        #expect(try row(goodWhen: "higher", points: [("2026-11-20", 7)]).betterWhen == Ja.Outcomes.higher)
        #expect(try row(goodWhen: "lower", points: [("2026-11-20", 7)]).betterWhen == Ja.Outcomes.lower)
        #expect(try row(goodWhen: "sideways", points: [("2026-11-20", 7)]).betterWhen == nil, "a way this app does not know is not claimed")
    }

    @Test("a rise is good for a higher-is-better KPI and bad for a lower-is-better one, and the word says it besides the colour",
          arguments: [("higher", Movement.Tone.better, Ja.Outcomes.better), ("lower", .worse, Ja.Outcomes.worse)])
    func rise(goodWhen: String, tone: Movement.Tone, word: String) throws {
        let move = try #require(try row(goodWhen: goodWhen, before: 3, points: [("2026-11-20", 7)]).move)
        #expect(move.sentence == "10月31日の3から4上がった。")
        #expect(move.tone == tone && move.toneWord == word)
    }

    @Test("a fall is bad for a higher-is-better KPI and good for a lower-is-better one",
          arguments: [("higher", Movement.Tone.worse, Ja.Outcomes.worse), ("lower", .better, Ja.Outcomes.better)])
    func fall(goodWhen: String, tone: Movement.Tone, word: String) throws {
        let move = try #require(try row(goodWhen: goodWhen, before: 9, points: [("2026-11-20", 7)]).move)
        #expect(move.sentence == "10月31日の9から2下がった。")
        #expect(move.tone == tone && move.toneWord == word)
    }

    @Test("a number that did not move says so, with no better or worse; a KPI that does not say which way is better colours nothing")
    func neutral() throws {
        let same = try #require(try row(before: 7, points: [("2026-11-20", 7)]).move)
        #expect(same.sentence == "10月31日の7から変わっていません。" && same.toneWord == nil && same.tone == .neutral)
        let unknown = try #require(try row(goodWhen: "sideways", before: 3, points: [("2026-11-20", 7)]).move)
        #expect(unknown.toneWord == nil && unknown.tone == .neutral && unknown.sentence.contains(Ja.Outcomes.rose))
    }

    @Test("there is no movement without both a number before the period and one in it")
    func noMove() throws {
        #expect(try row(points: [("2026-11-20", 7)]).move == nil, "no baseline")
        #expect(try row(before: 5, points: []).move == nil, "no number in the period")
        #expect(try row(points: []).move == nil)
    }

    @Test("while the first read is awaited the tab is loading, and an answer with no KPI is the empty state")
    func bodies() throws {
        #expect(UnitResults.body(of: nil, failureReason: nil, needsSignIn: false) == .loading)
        #expect(UnitResults.body(of: answered([]), failureReason: nil, needsSignIn: false) == .empty)
        let one = try card([("2026-11-20", 7)])
        guard case .kpis(let rows) = UnitResults.body(of: answered([one]), failureReason: nil, needsSignIn: false) else {
            Issue.record("no KPIs")
            return
        }
        #expect(rows.map(\.id) == ["k"])
        // A refresh under way keeps the numbers read before.
        #expect(UnitResults.body(of: answered([one]), failureReason: nil, needsSignIn: false) != .loading)
    }

    @Test("a read that failed shows the failure and no numbers, as the web does; an ended sign-in says that")
    func failures() throws {
        let one = try card([("2026-11-20", 7)])
        #expect(UnitResults.body(of: answered([one]), failureReason: "down", needsSignIn: false) == .failed("down"))
        #expect(UnitResults.body(of: nil, failureReason: "down", needsSignIn: false) == .failed("down"))
        #expect(UnitResults.body(of: answered([one]), failureReason: Ja.Desk.signInEnded, needsSignIn: true) == .signInEnded)
    }

    @Test("the tab is the owner's alone: an org the node refused takes the tab away, a read that failed or is awaited keeps its place")
    func access() {
        #expect(UnitResults.access(hasOrg: true, failureReason: nil, needsSignIn: false, hasAnswered: true) == .available)
        #expect(UnitResults.access(hasOrg: false, failureReason: nil, needsSignIn: false, hasAnswered: true) == .none, "refused or not the account's: no tab, no word")
        #expect(UnitResults.access(hasOrg: false, failureReason: nil, needsSignIn: false, hasAnswered: false) == .loading)
        #expect(UnitResults.access(hasOrg: false, failureReason: "down", needsSignIn: false, hasAnswered: false) == .unknown, "a failure is not a refusal")
        #expect(UnitResults.access(hasOrg: false, failureReason: "down", needsSignIn: false, hasAnswered: true) == .unknown, "an org that a partial failure left out is not refused")
        #expect(UnitResults.access(hasOrg: false, failureReason: Ja.Desk.signInEnded, needsSignIn: true, hasAnswered: false) == .unknown)
    }
}
