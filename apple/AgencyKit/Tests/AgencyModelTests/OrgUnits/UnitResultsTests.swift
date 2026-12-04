import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The results tab of a unit's page")
struct UnitResultsTests {
    private static let from = "2026-09-01"
    private static let until = "2026-11-29"

    private func row(unit: String = "count", before: Double? = nil, points: [(String, Double)]) throws -> UnitResults.Row {
        let card = KpiCard(series: try OutcomeSamples.series(unit: unit, before: before, points: points), until: Self.until)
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

    @Test("while the first read is awaited the tab is loading, and an answer with no KPI is the empty state")
    func bodies() throws {
        #expect(UnitResults.body(of: nil, loading: .loading, needsSignIn: false, hasAnswered: false) == .loading)
        #expect(UnitResults.body(of: nil, loading: .idle, needsSignIn: false, hasAnswered: false) == .loading)
        #expect(UnitResults.body(of: answered([]), loading: .loaded, needsSignIn: false, hasAnswered: true) == .empty)
        let one = try card([("2026-11-20", 7)])
        guard case .kpis(let rows) = UnitResults.body(of: answered([one]), loading: .loaded, needsSignIn: false, hasAnswered: true) else {
            Issue.record("no KPIs")
            return
        }
        #expect(rows.map(\.id) == ["k"])
        // A refresh under way keeps the numbers read before.
        #expect(UnitResults.body(of: answered([one]), loading: .loading, needsSignIn: false, hasAnswered: true) != .loading)
    }

    @Test("a read that failed shows the failure and no numbers, as the web does; an ended sign-in says that")
    func failures() throws {
        let one = try card([("2026-11-20", 7)])
        #expect(UnitResults.body(of: answered([one]), loading: .failed("down"), needsSignIn: false, hasAnswered: true) == .failed("down"))
        #expect(UnitResults.body(of: nil, loading: .failed("down"), needsSignIn: false, hasAnswered: false) == .failed("down"))
        #expect(UnitResults.body(of: answered([one]), loading: .failed(Ja.Desk.signInEnded), needsSignIn: true, hasAnswered: true) == .signInEnded)
    }

    @Test("the tab is the owner's alone: an org the node refused takes the tab away, a read that failed or is awaited keeps its place")
    func access() {
        #expect(UnitResults.access(hasOrg: true, loading: .loaded, needsSignIn: false, hasAnswered: true) == .available)
        #expect(UnitResults.access(hasOrg: false, loading: .loaded, needsSignIn: false, hasAnswered: true) == .none, "refused or not the account's: no tab, no word")
        #expect(UnitResults.access(hasOrg: false, loading: .loading, needsSignIn: false, hasAnswered: false) == .loading)
        #expect(UnitResults.access(hasOrg: false, loading: .idle, needsSignIn: false, hasAnswered: false) == .loading)
        #expect(UnitResults.access(hasOrg: false, loading: .failed("down"), needsSignIn: false, hasAnswered: false) == .unknown, "a failure is not a refusal")
        #expect(UnitResults.access(hasOrg: false, loading: .failed("down"), needsSignIn: false, hasAnswered: true) == .unknown, "an org that a partial failure left out is not refused")
        #expect(UnitResults.access(hasOrg: false, loading: .failed(Ja.Desk.signInEnded), needsSignIn: true, hasAnswered: false) == .unknown)
    }
}
