import AgencyAPI
import Foundation

/// The part of the chart under a unit, as the unit's page tells it: the unit and every unit below it, and the agents that sit in any of them (`web/src/pages/org-chart/model/subtree.ts`).
public enum UnitSubtree {
    /// The ids of a unit and of every unit under it, the unit first and each unit before its children. A unit the chart does not have gives none; a loop in the chart is walked once.
    public static func unitsUnder(_ unit: String, in tree: UnitTree) -> [String] {
        var found: [String] = []
        var seen: Set<String> = []
        func walk(_ id: String) {
            guard !seen.contains(id), tree.units[id] != nil else { return }
            seen.insert(id)
            found.append(id)
            for child in tree.childrenOf(id) { walk(child) }
        }
        walk(unit)
        return found
    }

    /// The teams of a unit and of every unit under it, the unit's own first: the ones whose state the unit's page tells. A unit that no harness runs is not a team (`web/src/pages/org-chart/model/subtree.ts`).
    public static func teamsUnder(_ unit: String, org: String, in tree: UnitTree) -> [UnitTeam] {
        unitsUnder(unit, in: tree).compactMap { id in
            guard let found = tree.units[id], found.team != nil else { return nil }
            return UnitTeam(org: org, team: found.id, label: found.label)
        }
    }

    /// The agents that sit in a unit or in a unit under it, in the order of the chart. An agent the org put in no unit is in none.
    public static func agentsUnder(_ unit: String, in chart: OrgChartAnswer, tree: UnitTree) -> [ChartMember] {
        let inside = Set(unitsUnder(unit, in: tree))
        return chart.members.filter { member in
            guard member.kind == .agent, let place = member.unit else { return false }
            return inside.contains(place)
        }
    }
}
