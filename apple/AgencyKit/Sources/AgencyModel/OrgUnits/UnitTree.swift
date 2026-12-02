import AgencyAPI
import Foundation

/// The units of an org as a tree: each unit, its children in the order the node gave, and the way from a top unit down to it. The chart gives a parent before
/// the units in it, and the tree keeps that order for the children of each unit.
public struct UnitTree: Equatable, Sendable {
    public let units: [String: ChartUnit]
    /// The units that have no parent, in the order given.
    public let roots: [String]
    private let children: [String: [String]]

    public init(units list: [ChartUnit]) {
        var units: [String: ChartUnit] = [:]
        for unit in list { units[unit.id] = unit }
        var children: [String: [String]] = [:]
        var roots: [String] = []
        for unit in list {
            // A unit whose parent the chart does not have is a top unit: it is never hidden for want of a parent.
            if let parent = unit.parent, units[parent] != nil {
                children[parent, default: []].append(unit.id)
            } else {
                roots.append(unit.id)
            }
        }
        self.units = units
        self.roots = roots
        self.children = children
    }

    public func childrenOf(_ id: String) -> [String] { children[id] ?? [] }

    /// The units from the top one down to this one, itself last; empty for a unit the chart does not have. A cycle ends where it comes back to a unit.
    public func pathOf(_ id: String) -> [ChartUnit] {
        var path: [ChartUnit] = []
        var seen: Set<String> = []
        var current = units[id]
        while let unit = current, !seen.contains(unit.id) {
            seen.insert(unit.id)
            path.append(unit)
            current = unit.parent.flatMap { units[$0] }
        }
        return path.reversed()
    }
}
