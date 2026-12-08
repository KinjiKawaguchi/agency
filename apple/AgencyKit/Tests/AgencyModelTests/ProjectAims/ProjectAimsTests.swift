@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// Where an aim's KPI is read from: the chart lists only the KPIs a target names, in the version its targets were set in; the definition lists every KPI of the org. A KPI on both is the chart's,
/// so that a target is said in the unit it was set in, and one the chart leaves out is the definition's.
@Suite("What a project aims at")
struct ProjectAimsTests {
    static let percent = #"{"id":"activation","label":"Activation","kind":"product","unit":"percent","goodWhen":"higher"}"#
    static let count = #"{"id":"signups","label":"Sign-ups","kind":"product","unit":"count","goodWhen":"higher"}"#

    static func chart(kpis: [String] = [percent], targetsOfApp: String = #"[{"kpi":"activation","value":"41.5","by":"2027-03-31"}]"#) throws -> OrgChartAnswer {
        let units = [
            #"{"id":"dev","label":"Dev","holds":{"people":0,"agents":0},"targets":[{"kpi":"signups","value":"900","by":"2027-06-30"}]}"#,
            #"{"id":"app","label":"App","parent":"dev","holds":{"people":0,"agents":0},"targets":\#(targetsOfApp)}"#,
            #"{"id":"web","label":"Web","parent":"dev","holds":{"people":0,"agents":0},"targets":[{"kpi":"activation","value":"99","by":"2027-01-01"}]}"#,
        ]
        let json = #"{"org":"acme","label":"Acme","version":3,"units":[\#(units.joined(separator: ","))],"members":[],"shape":2,"kpis":[\#(kpis.joined(separator: ","))]}"#
        return try JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    /// The team `app` aims the project `app#10` at `aimed` KPIs; `others` is the plan of the team `web`.
    static func definition(aimed: [(epic: String, kpi: String)], kpis: [String] = [percent, count], others: [(epic: String, kpi: String)] = []) throws -> OrgDefinition {
        func team(_ id: String, _ aims: [(epic: String, kpi: String)]?) -> String {
            let plan = aims.map { #","plan":{"allocation":{},"weeklyBudgetUsd":0,"aims":[\#($0.map { #"{"epic":"\#($0.epic)","kpi":"\#($0.kpi)"}"# }.joined(separator: ","))]}"# } ?? ""
            return #"{"id":"\#(id)","label":"\#(id)","department":null,"node":"http://n"\#(plan)}"#
        }
        let json = #"{"org":"acme","label":"Acme","departments":[],"people":[],"teams":[\#(team("app", aimed)),\#(team("web", others))],"kpis":[\#(kpis.joined(separator: ","))]}"#
        return try JSONDecoder().decode(OrgDefinition.self, from: Data(json.utf8))
    }

    static func aims(_ definition: OrgDefinition, _ chart: OrgChartAnswer, team: String = "app", epic: String = "app#10") -> [ProjectAims.Aim] {
        ProjectAims.aims(of: epic, team: team, definition: definition, chart: chart)
    }

    @Test("the KPI by its label and the target the team's own unit has for it, in the words of the goal tab")
    func targetOfTheTeamsUnit() throws {
        let found = Self.aims(try Self.definition(aimed: [("app#10", "activation")]), try Self.chart())
        #expect(found == [ProjectAims.Aim(kpi: "activation", words: .target(label: "Activation", line: Ja.UnitGoal.target("41.5%", "2027年3月31日")))])
    }

    @Test("the KPI is the chart's where both reads list it: the one the target was set in")
    func chartsKpi() throws {
        let nowCount = #"{"id":"activation","label":"Activation, as now","kind":"product","unit":"count","goodWhen":"higher"}"#
        let found = Self.aims(try Self.definition(aimed: [("app#10", "activation")], kpis: [nowCount]), try Self.chart())
        #expect(found.first?.words == .target(label: "Activation", line: Ja.UnitGoal.target("41.5%", "2027年3月31日")))
    }

    @Test("a KPI the chart leaves out, since no target names it, is the definition's, with no target")
    func definitionsKpi() throws {
        let found = Self.aims(try Self.definition(aimed: [("app#10", "signups")]), try Self.chart())
        #expect(found == [ProjectAims.Aim(kpi: "signups", words: .withoutTarget(label: "Sign-ups"))])
    }

    @Test("a KPI that only a unit above has a target for is named alone: that target is a reference, not the project's")
    func aboveIsNotTheProjects() throws {
        let chart = try Self.chart(kpis: [Self.percent, Self.count], targetsOfApp: "[]")
        let found = Self.aims(try Self.definition(aimed: [("app#10", "signups")]), chart)
        #expect(found.first?.words == .withoutTarget(label: "Sign-ups"))
    }

    @Test("a KPI neither read lists is named by its id, never left out")
    func unknown() throws {
        let found = Self.aims(try Self.definition(aimed: [("app#10", "churn")]), try Self.chart())
        #expect(found == [ProjectAims.Aim(kpi: "churn", words: .unknown)])
    }

    @Test("every aim of the project in the order of the plan, and none of another project")
    func order() throws {
        let definition = try Self.definition(aimed: [("app#10", "signups"), ("app#11", "activation"), ("app#10", "activation")])
        #expect(Self.aims(definition, try Self.chart()).map(\.kpi) == ["signups", "activation"])
    }

    @Test("the link is by ids only: the aims of another team, and the targets of a unit that bears the team's name, are not the project's")
    func byIds() throws {
        let definition = try Self.definition(aimed: [], others: [("app#10", "activation")])
        #expect(Self.aims(definition, try Self.chart()).isEmpty, "the plan of the team web names the epic, not the plan of app")
        let web = Self.aims(definition, try Self.chart(), team: "web")
        #expect(web.first?.words == .target(label: "Activation", line: Ja.UnitGoal.target("99%", "2027年1月1日")), "the unit web's own target, not app's")
    }

    @Test("the project's reference is compared whole: an aim at a reference that only starts like it is not the project's")
    func wholeReference() throws {
        let definition = try Self.definition(aimed: [("app#100", "activation"), ("app#1", "activation")])
        #expect(Self.aims(definition, try Self.chart(), epic: "app#10").isEmpty)
    }

    @Test("a team with no plan, and a plan with no aim, give none")
    func none() throws {
        let noPlan = try JSONDecoder().decode(OrgDefinition.self, from: Data(#"{"org":"acme","label":"Acme","departments":[],"people":[],"teams":[{"id":"app","label":"app","department":null,"node":"http://n"}]}"#.utf8))
        #expect(Self.aims(noPlan, try Self.chart()).isEmpty)
        #expect(Self.aims(try Self.definition(aimed: []), try Self.chart()).isEmpty)
    }

    @Test("a unit with no target says 'this unit' on its own page and its name on a unit above's, in the web's words")
    func noTargetWords() {
        #expect(ProjectAims.noTarget(isTeamsPage: true, teamName: "App") == Ja.UnitGoal.noTarget)
        #expect(ProjectAims.noTarget(isTeamsPage: false, teamName: "App") == "Appには、この KPI の目標がありません。")
    }
}
