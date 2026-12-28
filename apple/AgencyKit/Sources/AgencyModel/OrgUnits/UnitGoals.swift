import AgencyAPI
import Foundation

/// What the goal tab of a unit's page says (`web/src/pages/org-chart/ui/tabs/goal/goalModel.ts`): for each KPI that the unit or a unit above it has a target for, the unit's own target and the
/// nearest one above, which is a reference and never the unit's own. A target is in the signed definition, so every reader of the chart sees it; the numbers beside it are the owner's.
public enum UnitGoals {
    public struct Goal: Equatable, Identifiable, Sendable {
        public let id: String
        public let label: String
        /// The unit's own target, said in the KPI's unit; `nil` when the unit has none for this KPI, which `Ja.UnitGoal.noTarget` says.
        public let target: String?
        /// The nearest target among the units above, as a reference; `nil` when none has one.
        public let above: String?
    }

    /// What the tab's frame holds.
    public enum Body: Equatable, Sendable {
        /// No target at this unit or above it.
        case empty
        case goals([Goal])
        /// Whether a line about the units above is drawn at all: only when a goal has one.
        public var hasAbove: Bool {
            if case .goals(let goals) = self { goals.contains { $0.above != nil } } else { false }
        }
    }

    /// The goals of `unitID`, in the order the definition lists the KPIs. A KPI that only a unit above has a target for is listed with no target of its own.
    public static func body(of unitID: String, in chart: OrgChartAnswer) -> Body {
        guard let unit = chart.units.first(where: { $0.id == unitID }) else { return .empty }
        let above = unitsAbove(unit, in: chart)
        let goals = (chart.kpis ?? []).compactMap { kpi -> Goal? in // stand-in-ok(optional): a chart that lists no KPI has no target to say
            let own = target(of: unit, for: kpi.id)
            let nearest = above.lazy.compactMap { one in target(of: one, for: kpi.id).map { (one, $0) } }.first
            guard own != nil || nearest != nil else { return nil }
            return Goal(
                id: kpi.id, label: kpi.label,
                target: own.map { targetLine($0, of: kpi) },
                above: nearest.map { Ja.UnitGoal.above($0.0.label, value($0.1, of: kpi), OutcomeFormat.day($0.1.by)) }
            )
        }
        return goals.isEmpty ? .empty : .goals(goals)
    }

    private static func target(of unit: ChartUnit, for kpi: String) -> ChartTarget? { unit.targets?.first { $0.kpi == kpi } }

    /// The units above `unit`, nearest first.
    private static func unitsAbove(_ unit: ChartUnit, in chart: OrgChartAnswer) -> [ChartUnit] {
        var above: [ChartUnit] = []
        var seen: Set<String> = [unit.id]
        var at = unit.parent
        while let id = at, seen.insert(id).inserted, let parent = chart.units.first(where: { $0.id == id }) {
            above.append(parent)
            at = parent.parent
        }
        return above
    }

    /// A target in the words of the goal tab: its figure in the KPI's unit and its date.
    static func targetLine(_ target: ChartTarget, of kpi: Kpi) -> String { Ja.UnitGoal.target(value(target, of: kpi), OutcomeFormat.day(target.by)) }

    /// A target's figure in its KPI's unit. The definition holds it as decimal text; one that is no number is said as it came.
    private static func value(_ target: ChartTarget, of kpi: Kpi) -> String {
        Double(target.value).map { OutcomeFormat.value($0, unit: kpi.unit) } ?? target.value
    }
}
