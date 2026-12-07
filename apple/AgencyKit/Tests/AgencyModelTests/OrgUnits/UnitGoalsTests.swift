import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("The goal tab of a unit's page")
struct UnitGoalsTests {
    /// `org` heads `dev`, which holds `app`; `dev` has a target for revenue and activation, `app` for activation only; `other` sits beside `dev` and has none.
    private static func chart(kpis: String? = Self.kpis, withTargets: Bool = true) throws -> OrgChartAnswer {
        func unit(_ id: String, parent: String?, targets: String?) -> String {
            let parent = parent.map { #","parent":"\#($0)""# } ?? ""
            let targets = (withTargets ? targets : nil).map { #","targets":\#($0)"# } ?? ""
            return #"{"id":"\#(id)","label":"\#(id.uppercased())","holds":{"people":0,"agents":0}\#(parent)\#(targets)}"#
        }
        let units = [
            unit("org", parent: nil, targets: nil),
            unit("dev", parent: "org", targets: #"[{"kpi":"revenue","value":"1200000","by":"2027-06-30"},{"kpi":"activation","value":"50","by":"2027-03-31"}]"#),
            unit("app", parent: "dev", targets: #"[{"kpi":"activation","value":"41.5","by":"2027-03-31"}]"#),
            unit("other", parent: "org", targets: nil),
        ]
        let kpis = kpis.map { #","kpis":\#($0)"# } ?? ""
        let json = #"{"org":"acme","label":"Acme","version":3,"units":[\#(units.joined(separator: ","))],"members":[],"shape":2\#(kpis)}"#
        return try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    static let kpis = #"[{"id":"revenue","label":"Revenue","kind":"business","unit":"money","currency":"JPY","goodWhen":"higher"},{"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"}]"#

    private func goals(_ unit: String, _ chart: OrgChartAnswer) throws -> [UnitGoals.Goal] {
        guard case .goals(let goals) = UnitGoals.body(of: unit, in: chart) else { throw TestError.noGoals }
        return goals
    }

    private enum TestError: Error { case noGoals }

    @Test("a unit's own target is said in the KPI's unit and its date, and the nearest target above is a reference with the unit's name")
    func own() throws {
        let goals = try goals("app", try Self.chart())
        #expect(goals.map(\.id) == ["revenue", "activation"], "the order of the definition's KPIs")
        let activation = try #require(goals.last)
        #expect(activation.target == Ja.UnitGoal.target("41.5%", "2027年3月31日"))
        #expect(activation.above == Ja.UnitGoal.above("DEV", "50%", "2027年3月31日"))
    }

    @Test("a KPI that only a unit above has a target for is listed with no target of its own: a unit does not inherit one")
    func notInherited() throws {
        let revenue = try #require(try goals("app", try Self.chart()).first)
        #expect(revenue.target == nil)
        #expect(revenue.above == Ja.UnitGoal.above("DEV", "￥1,200,000", "2027年6月30日"))
    }

    @Test("the nearest target above is the one said, not the one further up")
    func nearest() throws {
        let json = #"{"org":"acme","label":"Acme","version":1,"units":[{"id":"a","label":"A","holds":{"people":0,"agents":0},"targets":[{"kpi":"n","value":"1","by":"2027-01-01"}]},{"id":"b","label":"B","parent":"a","holds":{"people":0,"agents":0},"targets":[{"kpi":"n","value":"2","by":"2027-02-01"}]},{"id":"c","label":"C","parent":"b","holds":{"people":0,"agents":0}}],"members":[],"kpis":[{"id":"n","label":"N","kind":"business","unit":"count","goodWhen":"higher"}]}"#
        let chart = try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
        #expect(try goals("c", chart).first?.above == Ja.UnitGoal.above("B", "2", "2027年2月1日"))
    }

    @Test("a unit with no target of its own or above has no goals, and says so")
    func empty() throws {
        #expect(UnitGoals.body(of: "other", in: try Self.chart()) == .empty)
        #expect(UnitGoals.body(of: "missing", in: try Self.chart()) == .empty)
    }

    @Test("a chart with no targets, or no KPIs, is no goals, not a failure")
    func notSaid() throws {
        #expect(UnitGoals.body(of: "app", in: try Self.chart(withTargets: false)) == .empty)
        #expect(UnitGoals.body(of: "app", in: try Self.chart(kpis: nil)) == .empty)
    }

    @Test("a target of a KPI the chart does not list is not said")
    func unknownKpi() throws {
        let only = #"[{"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"}]"#
        #expect(try goals("app", try Self.chart(kpis: only)).map(\.id) == ["activation"])
    }

    @Test("a parent chain that loops ends, and a unit is never its own reference")
    func loop() throws {
        let json = #"{"org":"acme","label":"Acme","version":1,"units":[{"id":"a","label":"A","parent":"b","holds":{"people":0,"agents":0},"targets":[{"kpi":"n","value":"1","by":"2027-01-01"}]},{"id":"b","label":"B","parent":"a","holds":{"people":0,"agents":0}}],"members":[],"kpis":[{"id":"n","label":"N","kind":"business","unit":"count","goodWhen":"higher"}]}"#
        let chart = try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
        #expect(try goals("a", chart).first?.above == nil)
        #expect(try goals("b", chart).first?.above == Ja.UnitGoal.above("A", "1", "2027年1月1日"))
    }

    @Test("a figure that is no number is said as the definition wrote it")
    func notANumber() throws {
        let json = #"{"org":"acme","label":"Acme","version":1,"units":[{"id":"a","label":"A","holds":{"people":0,"agents":0},"targets":[{"kpi":"n","value":"soon","by":"2027-01-01"}]}],"members":[],"kpis":[{"id":"n","label":"N","kind":"business","unit":"count","goodWhen":"higher"}]}"#
        let chart = try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
        #expect(try goals("a", chart).first?.target == Ja.UnitGoal.target("soon", "2027年1月1日"))
    }

    @Test("the line about the units above is drawn only when a goal has one")
    func aboveLine() throws {
        #expect(UnitGoals.body(of: "app", in: try Self.chart()).hasAbove)
        #expect(!UnitGoals.body(of: "dev", in: try Self.chart()).hasAbove)
        #expect(!UnitGoals.Body.empty.hasAbove)
    }

    private func rows() throws -> [UnitResults.Row] {
        [UnitResults.Row(card: KpiCard(series: try OutcomeSamples.series(unit: "count", before: nil, points: [("2026-11-20", 7)]), until: "2026-11-29"), from: "2026-09-01", until: "2026-11-29")]
    }

    @Test("a viewer the node refuses the numbers to has no course and is told nothing; a read that fails is said once; the numbers are by KPI")
    func course() throws {
        #expect(UnitGoals.course(access: .none, body: .loading) == .none, "an org the owner's read does not list says nothing, whatever the body")
        #expect(UnitGoals.course(access: .none, body: .failed("x")) == .none)
        #expect(UnitGoals.course(access: .loading, body: .loading) == .loading)
        #expect(UnitGoals.course(access: .unknown, body: .failed("x")) == .failed)
        #expect(UnitGoals.course(access: .unknown, body: .signInEnded) == .failed)
        let rows = try rows()
        let ready = UnitGoals.course(access: .available, body: .kpis(rows))
        #expect(ready.row(of: rows[0].id) == rows[0])
        #expect(ready.row(of: "other") == nil)
        #expect(UnitGoals.Course.loading.row(of: rows[0].id) == nil)
        #expect(UnitGoals.course(access: .available, body: .empty) == .ready([:]))
    }
}
