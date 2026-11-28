import AgencyAPI
import Foundation

/// A person or an agent drawn in one place of the chart. A head of several units is drawn once in each unit it heads and once where it sits;
/// every drawing is a node of its own (`id`), and a line goes to the one the line's owner is under.
public struct ChartNode: Equatable, Sendable, Identifiable {
    /// Unique on the chart: the area it is drawn in, and the member.
    public let id: String
    public let member: ChartMember
    /// It heads the unit whose area it is drawn in.
    public let isHeadOfArea: Bool
    /// It is the org's head.
    public let isOrgHead: Bool
    /// The label of who they report to, when the chart says it.
    public let reportsToLabel: String?

    /// How many units they head: more than one is marked wherever they are drawn.
    public var headsCount: Int { member.heads.count }
}

/// A line from one who reports (`from`) to the one they report to (`to`), by the ids of the nodes it joins.
public struct ChartLine: Equatable, Sendable, Identifiable {
    public let from: String
    public let to: String
    public var id: String { "\(from)>\(to)" }
}

/// An area of the chart: a unit with the nodes drawn in it and the areas nested in it. A folded area holds neither.
public struct ChartArea: Equatable, Sendable, Identifiable {
    public let unit: ChartUnit
    /// How deep the area is nested; a unit at the top is 0.
    public let depth: Int
    public let isFolded: Bool
    /// Its head's label, when the unit names a head the chart knows.
    public let headLabel: String?
    /// The label of the lead the team's runtime names, when it is not the unit's head.
    public let runtimeLeadLabel: String?
    public let nodes: [ChartNode]
    public let children: [ChartArea]

    public var id: String { unit.id }
}

/// What the chart draws, worked out from the node's answer: the nodes of no unit at the top, the units as nested areas, and the lines of "reports to".
public struct ChartDrawing: Equatable, Sendable {
    public let orgLabel: String
    /// Those the org put in no unit.
    public let top: [ChartNode]
    public let areas: [ChartArea]
    /// Only between nodes that are drawn: a member inside a folded unit has no node, and so no line.
    public let lines: [ChartLine]

    /// The id of the top group's nodes, for a line that ends there.
    public static let topArea = "top"

    /// - Parameters:
    ///   - folded: the ids of the units drawn folded.
    public init(_ chart: OrgChartAnswer, folded: Set<String>) {
        let index = ChartIndex(chart)
        let areas = index.topUnits.map { index.area($0, depth: 0, folded: folded, visited: []) }
        let top = index.members.filter { index.isTop($0) }.map { index.node($0, in: Self.topArea, headOf: nil) }
        self.orgLabel = chart.label
        self.top = top
        self.areas = areas
        self.lines = index.lines(top: top, areas: areas)
    }

    /// The default fold: a unit more than one level below the top is folded, so that a large org opens as a summary.
    public static func defaultFolded(_ chart: OrgChartAnswer) -> Set<String> {
        let index = ChartIndex(chart)
        return Set(chart.units.filter { index.depth(of: $0) >= 2 }.map(\.id))
    }

    /// Every node drawn, the top's and the areas'.
    public var allNodes: [ChartNode] { top + areas.flatMap(Self.nodes(in:)) }

    private static func nodes(in area: ChartArea) -> [ChartNode] { area.nodes + area.children.flatMap(nodes(in:)) }
}

/// The lookups over the answer that the drawing is built with.
private struct ChartIndex {
    let chart: OrgChartAnswer
    let members: [ChartMember]
    private let memberByID: [String: ChartMember]
    private let unitByID: [String: ChartUnit]
    private let childrenOf: [String: [ChartUnit]]

    init(_ chart: OrgChartAnswer) {
        self.chart = chart
        members = chart.members
        memberByID = Dictionary(chart.members.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        unitByID = Dictionary(chart.units.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        childrenOf = Dictionary(grouping: chart.units.filter { $0.parent != nil }, by: { $0.parent ?? "" })
    }

    /// A unit at the top: no parent, or a parent the answer does not hold.
    var topUnits: [ChartUnit] { chart.units.filter { $0.parent.map { unitByID[$0] == nil } ?? true } }

    /// A member of no unit, or of a unit the answer does not hold.
    func isTop(_ member: ChartMember) -> Bool { member.unit.map { unitByID[$0] == nil } ?? true }

    func depth(of unit: ChartUnit) -> Int {
        var depth = 0
        var current = unit
        var seen: Set<String> = [unit.id]
        while let parent = current.parent.flatMap({ unitByID[$0] }), seen.insert(parent.id).inserted {
            depth += 1
            current = parent
        }
        return depth
    }

    func area(_ unit: ChartUnit, depth: Int, folded: Set<String>, visited: Set<String>) -> ChartArea {
        let isFolded = folded.contains(unit.id)
        let seen = visited.union([unit.id])
        let nested = (childrenOf[unit.id] ?? []).filter { !seen.contains($0.id) }
        return ChartArea(
            unit: unit, depth: depth, isFolded: isFolded,
            headLabel: unit.head.flatMap { memberByID[$0]?.label },
            runtimeLeadLabel: unit.runtimeLead.map { lead in lead.party.flatMap { memberByID[$0]?.label } ?? lead.name },
            nodes: isFolded ? [] : nodes(of: unit),
            children: isFolded ? [] : nested.map { area($0, depth: depth + 1, folded: folded, visited: seen) }
        )
    }

    /// The nodes of a unit's area: the head first, then those who sit in it, and the head of it who sits elsewhere is drawn here too.
    private func nodes(of unit: ChartUnit) -> [ChartNode] {
        let sitting = members.filter { $0.unit == unit.id }
        let head = unit.head.flatMap { memberByID[$0] }
        let ordered = (head.map { [$0] } ?? []) + sitting.filter { $0.id != head?.id }
        return ordered.map { node($0, in: unit.id, headOf: unit.id) }
    }

    func node(_ member: ChartMember, in area: String, headOf unit: String?) -> ChartNode {
        ChartNode(
            id: "\(area)/\(member.id)", member: member, isHeadOfArea: unit.map { member.heads.contains($0) } ?? false,
            isOrgHead: member.id == chart.head, reportsToLabel: member.reportsTo.flatMap { memberByID[$0]?.label }
        )
    }

    // MARK: Lines

    /// A line for each member drawn where they sit who reports to someone drawn: to the manager's drawing in the nearest unit above the
    /// member's own that the manager heads, else to where the manager sits.
    func lines(top: [ChartNode], areas: [ChartArea]) -> [ChartLine] {
        var drawn: [String: ChartNode] = [:]
        var visibleUnits: Set<String> = []
        func collect(_ area: ChartArea) {
            visibleUnits.insert(area.unit.id)
            for node in area.nodes { drawn[node.id] = node }
            area.children.forEach(collect)
        }
        areas.forEach(collect)
        for node in top { drawn[node.id] = node }
        var result: [ChartLine] = []
        for member in members {
            guard let managerID = member.reportsTo, memberByID[managerID] != nil else { continue }
            let home = member.unit.flatMap { unitByID[$0] == nil ? nil : $0 } ?? ChartDrawing.topArea
            let from = "\(home)/\(member.id)"
            guard drawn[from] != nil, let to = target(of: managerID, from: member, drawn: drawn) else { continue }
            result.append(ChartLine(from: from, to: to))
        }
        return result
    }

    private func target(of managerID: String, from member: ChartMember, drawn: [String: ChartNode]) -> String? {
        guard let manager = memberByID[managerID] else { return nil }
        var seen: Set<String> = []
        var unit = member.unit.flatMap { unitByID[$0] }
        while let current = unit, seen.insert(current.id).inserted {
            if manager.heads.contains(current.id), drawn["\(current.id)/\(managerID)"] != nil { return "\(current.id)/\(managerID)" }
            unit = current.parent.flatMap { unitByID[$0] }
        }
        let home = manager.unit.flatMap { unitByID[$0] == nil ? nil : $0 } ?? ChartDrawing.topArea
        return drawn["\(home)/\(managerID)"] != nil ? "\(home)/\(managerID)" : nil
    }
}
