import AgencyAPI
import Foundation

/// One match of a search of the org's tree: a unit or a member, with the units above it named, so that two with the same name are told apart.
public struct UnitSearchHit: Equatable, Sendable, Identifiable {
    public enum Target: Equatable, Sendable {
        case unit(String)
        /// A member, with the place (a unit's id, or `UnitMembers.orgPlace`) whose rows they are in.
        case member(id: String, place: String)
    }

    public let target: Target
    public let label: String
    /// The names of the units above it, from the highest; for a member, down to the unit they sit in.
    public let path: [String]
    /// What kind of member it is; `nil` for a unit.
    public let memberKind: ChartMember.Kind?

    public var id: String {
        switch target {
        case .unit(let id): "unit/\(id)"
        case .member(let id, let place): "member/\(place)/\(id)"
        }
    }
}

/// Searching the org's tree by name, and making room in the tree for what was found.
public enum UnitSearch {
    /// The most matches listed.
    public static let limit = 50

    /// The units and members whose name holds `query`, units first, each in the chart's order; none for an empty query.
    public static func hits(for query: String, in chart: OrgChartAnswer, tree: UnitTree) -> [UnitSearchHit] {
        let words = query.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return [] }
        let units = chart.units.filter { $0.label.localizedCaseInsensitiveContains(words) }.map { unit in
            UnitSearchHit(target: .unit(unit.id), label: unit.label, path: tree.pathOf(unit.id).dropLast().map(\.label), memberKind: nil)
        }
        let members = chart.members.filter { $0.label.localizedCaseInsensitiveContains(words) }.map { member in
            UnitSearchHit(
                target: .member(id: member.id, place: member.unit ?? UnitMembers.orgPlace), label: member.label,
                path: member.unit.map { tree.pathOf($0).map(\.label) } ?? [], memberKind: member.kind
            )
        }
        return Array((units + members).prefix(limit))
    }

    /// What the tree needs for the match to be a row of it: the units above it unfolded, and each of them showing all its children.
    public static func revealing(
        _ hit: UnitSearchHit, in tree: UnitTree, folded: Set<String>, limits: [String: Int]
    ) -> (folded: Set<String>, limits: [String: Int]) {
        let above: [ChartUnit]
        switch hit.target {
        case .unit(let id): above = Array(tree.pathOf(id).dropLast())
        case .member(_, let place): above = tree.pathOf(place)
        }
        var raised = limits
        for unit in above {
            let all = tree.childrenOf(unit.id).count
            if let current = raised[unit.id], current >= all { continue }
            raised[unit.id] = all
        }
        return (folded.subtracting(above.map(\.id)), raised)
    }
}
