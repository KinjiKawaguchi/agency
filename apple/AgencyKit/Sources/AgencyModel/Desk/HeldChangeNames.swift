import AgencyAPI
import Foundation

/// What the app knows of the names and present values a held change refers to, from what it has read of the org: a unit, a team and a KPI by the name the org gives it, and the present
/// target and weekly budget of a unit. Each answers nothing for what was not read or is not there, and the change is then said with the id, or in the node's own words.
public struct HeldChangeNames: Equatable, Sendable {
    public struct Target: Equatable, Sendable {
        public let value: String
        public let by: String

        public init(value: String, by: String) {
            self.value = value
            self.by = by
        }
    }

    public var units: [String: String]
    public var teams: [String: String]
    public var kpis: [String: String]
    public var targets: [String: Target]
    public var budgets: [String: Int]

    /// Nothing is known: every name is the id, and no present value is said.
    public static let none = HeldChangeNames()

    public init(units: [String: String] = [:], teams: [String: String] = [:], kpis: [String: String] = [:], targets: [String: Target] = [:], budgets: [String: Int] = [:]) {
        self.units = units
        self.teams = teams
        self.kpis = kpis
        self.targets = targets
        self.budgets = budgets
    }

    /// The key of a thing that belongs to an org: the same id is another thing in another org.
    public static func key(_ org: String, _ id: String) -> String { "\(org)/\(id)" }
    static func key(_ org: String, _ unit: String, _ kpi: String) -> String { "\(org)/\(unit)/\(kpi)" }

    func unit(_ org: String, _ id: String) -> String? { units[Self.key(org, id)] }
    func team(_ org: String, _ id: String) -> String? { teams[Self.key(org, id)] ?? unit(org, id) }
    func kpi(_ org: String, _ id: String) -> String? { kpis[Self.key(org, id)] }
    func target(_ org: String, unit: String, kpi: String) -> Target? { targets[Self.key(org, unit, kpi)] }
    func budget(_ org: String, unit: String) -> Int? { budgets[Self.key(org, unit)] }
}

/// What reading the names of an org needs from the node: its chart (the units' names and targets, and the KPIs they name), the KPIs the org states, and the budgets of its units.
/// `NodeClient` is the real one.
public protocol HeldChangeNamesSource: Sendable {
    func orgChart(org: String) async throws -> OrgChartAnswer
    func outcomes(org: String, days: Int) async throws -> Outcomes
    func unitBudgets(org: String) async throws -> UnitBudgets
}

extension NodeClient: HeldChangeNamesSource {}

extension HeldChangeNames {
    /// The names for the orgs that hold a change that needs them: the teams from the account's own list, and each org's units, targets, KPIs and budgets as far as the node answers (a read that
    /// does not come is left out, and what it would have named is said by its id). Nothing is read for an org with no such change.
    public static func read(for me: Me, from source: any HeldChangeNamesSource) async -> HeldChangeNames {
        var names = HeldChangeNames()
        let needing = Set(me.rootChanges.filter { RootChangeKind.needsNames($0.kind) }.map(\.org))
        for org in me.orgs where needing.contains(org.id) {
            for team in org.teams { names.teams[key(org.id, team.id)] = team.label }
            if let chart = try? await source.orgChart(org: org.id) {
                for unit in chart.units {
                    names.units[key(org.id, unit.id)] = unit.label
                    for target in unit.targets ?? [] { names.targets[key(org.id, unit.id, target.kpi)] = Target(value: target.value, by: target.by) }
                }
                for kpi in chart.kpis ?? [] { names.kpis[key(org.id, kpi.id)] = kpi.label }
            }
            // The KPIs the chart does not name (one no unit has a target for) are the org's own list.
            if let outcomes = try? await source.outcomes(org: org.id, days: 1) {
                for series in outcomes.series where names.kpis[key(org.id, series.kpi.id)] == nil { names.kpis[key(org.id, series.kpi.id)] = series.kpi.label }
            }
            if let budgets = try? await source.unitBudgets(org: org.id) {
                for row in budgets.units { if let unit = row.unit, let cap = row.capUsd { names.budgets[key(org.id, unit)] = cap } }
            }
        }
        return names
    }
}

/// The kinds of held change the app words from the org's names (those beyond the four that name only a member or a device).
enum RootChangeKind {
    static func needsNames(_ kind: String?) -> Bool {
        switch kind {
        case "setAim", "clearAim", "setTarget", "clearTarget", "setUnitBudget", "clearUnitBudget", "setTalkCustody", "unitChange": true
        default: false
        }
    }
}
