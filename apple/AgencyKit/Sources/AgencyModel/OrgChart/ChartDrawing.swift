import AgencyAPI
import Foundation

/// What a node is in the area it is drawn in: the head of it, as its kind of area says.
public enum ChartRole: Equatable, Sendable {
    case organization, department, team
}

/// A person or an agent drawn in one place of the chart. A head of several areas is drawn in each of them, where they sit and as a copy in the
/// others; every drawing is a node of its own (`id`).
public struct ChartNode: Equatable, Sendable, Identifiable {
    /// Unique on the chart: the area and the member.
    public let id: String
    public let member: ChartMember
    /// What they are in this area when they head it; `nil` for one who heads nothing here.
    public let role: ChartRole?
    /// Drawn here because they head this area, not because they sit in it.
    public let isCopy: Bool
    /// How many areas they head, the org's own included: more than one is a member who heads several.
    public let headsCount: Int
    /// The unit they sit in, said on a copy; `nil` on one that is not a copy, and for a member of no unit.
    public let sitsIn: String?
    /// The label of who they report to, said where they sit (not on a copy).
    public let reportsToLabel: String?
}

/// A line from one who reports to the one they report to, by where each ends: a node's card, or the header of the outermost folded unit that
/// hides it (`ChartDrawing.card(_:)`, `ChartDrawing.header(_:)`).
public struct ChartLine: Equatable, Sendable, Identifiable {
    public let from: String
    public let to: String
    public var id: String { "\(from)>\(to)" }
}

/// An area of the chart: a unit with the nodes drawn in it and the areas nested in it. A folded area draws neither.
public struct ChartArea: Equatable, Sendable, Identifiable {
    public let unit: ChartUnit
    /// How deep the area is nested; a unit at the top is 0.
    public let depth: Int
    public let isFolded: Bool
    /// There is something in it to fold: a node or an area.
    public let isFoldable: Bool
    /// What the head of the unit is as the unit says, and who: `nil` when the unit names no head the chart knows.
    public let head: (role: ChartRole, label: String)?
    /// The label of the lead the team's runtime names, when it is not the unit's head.
    public let runtimeLeadLabel: String?
    public let nodes: [ChartNode]
    public let children: [ChartArea]

    public var id: String { unit.id }

    public static func == (left: ChartArea, right: ChartArea) -> Bool {
        left.unit == right.unit && left.depth == right.depth && left.isFolded == right.isFolded && left.isFoldable == right.isFoldable
            && left.head?.role == right.head?.role && left.head?.label == right.head?.label
            && left.runtimeLeadLabel == right.runtimeLeadLabel && left.nodes == right.nodes && left.children == right.children
    }
}

/// What the chart draws, worked out from the node's answer: the org's own area with its nodes, the units as nested areas, and the lines of
/// "reports to". The node has worked out who reports to whom; this only says where each person and agent is drawn.
public struct ChartDrawing: Equatable, Sendable {
    public let orgLabel: String
    /// The nodes of the org's own area: its head, and those the org put in no unit.
    public let orgNodes: [ChartNode]
    public let areas: [ChartArea]
    /// A line for each node where it sits that reports to someone drawn, to the manager's node in the nearest area above (or its own) in which they are
    /// drawn, else where they sit; a line into a folded unit ends on that unit's header.
    public let lines: [ChartLine]
    /// The units with something in them to fold, in the order of the chart.
    public let foldable: [String]
    /// The units drawn folded.
    public let folded: Set<String>

    /// Every unit that can be folded is, and so there is nothing more to fold.
    public var isAllFolded: Bool { foldable.allSatisfy(folded.contains) }
    public var isNoneFolded: Bool { folded.isEmpty }

    public var isEmpty: Bool { orgNodes.isEmpty && areas.isEmpty }

    /// Where a line ends: a node's card, or the header of a unit.
    public static func card(_ node: String) -> String { "card:\(node)" }
    public static func header(_ unit: String) -> String { "head:\(unit)" }

    /// - Parameters:
    ///   - folded: the ids of the units drawn folded.
    public init(_ chart: OrgChartAnswer, folded: Set<String>) {
        let layout = ChartLayout(chart)
        orgLabel = chart.label
        orgNodes = layout.cards(of: ChartLayout.org)
        areas = layout.topUnits.map { layout.area($0, depth: 0, folded: folded, visited: []) }
        lines = layout.lines(folded: folded)
        foldable = layout.foldable
        self.folded = folded.intersection(layout.foldable)
    }

    /// Every node drawn, the org's and the areas'.
    public var allNodes: [ChartNode] { orgNodes + areas.flatMap(Self.nodes(in:)) }

    private static func nodes(in area: ChartArea) -> [ChartNode] { area.nodes + area.children.flatMap(nodes(in:)) }
}

/// The areas of the answer laid out as if every unit were open, which the folded drawing and its lines are cut from.
private struct ChartLayout {
    static let org = ""

    let chart: OrgChartAnswer
    private let memberByID: [String: ChartMember]
    private let unitByID: [String: ChartUnit]
    private let childrenOf: [String: [ChartUnit]]
    /// The cards of every area, the org's under `org`.
    private let cardsByArea: [String: [ChartNode]]

    init(_ chart: OrgChartAnswer) {
        self.chart = chart
        let members = Dictionary(chart.members.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let units = Dictionary(chart.units.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        memberByID = members
        unitByID = units
        // A unit whose parent the answer does not hold is at the top.
        childrenOf = Dictionary(grouping: chart.units, by: { $0.parent.flatMap { units[$0] == nil ? nil : $0 } ?? Self.org })
        var cards: [String: [ChartNode]] = [:]
        for areaID in [Self.org] + chart.units.map(\.id) {
            cards[areaID] = Self.cards(of: areaID, chart: chart, members: members, units: units)
        }
        cardsByArea = cards
    }

    var topUnits: [ChartUnit] { childrenOf[Self.org] ?? [] }

    func cards(of area: String) -> [ChartNode] { cardsByArea[area] ?? [] }

    var foldable: [String] {
        chart.units.filter { !(cardsByArea[$0.id] ?? []).isEmpty || !(childrenOf[$0.id] ?? []).isEmpty }.map(\.id)
    }

    // MARK: Cards

    /// The cards of an area: its head first (sitting there, or a copy), then whoever sits there in the order the node gave them.
    private static func cards(of area: String, chart: OrgChartAnswer, members: [String: ChartMember], units: [String: ChartUnit]) -> [ChartNode] {
        let headID = area == org ? chart.head : units[area]?.head
        let head = headID.flatMap { members[$0] }
        func home(_ member: ChartMember) -> String { member.unit.flatMap { units[$0] == nil ? nil : $0 } ?? org }
        func card(_ member: ChartMember) -> ChartNode {
            let isCopy = home(member) != area
            let role: ChartRole? = area == org
                ? (chart.head == member.id ? .organization : nil)
                : (units[area]?.head == member.id ? (units[area]?.team == nil ? .department : .team) : nil)
            return ChartNode(
                id: "\(area)/\(member.id)", member: member, role: role, isCopy: isCopy,
                headsCount: member.heads.count + (chart.head == member.id ? 1 : 0),
                sitsIn: isCopy ? member.unit.flatMap { units[$0]?.label } : nil,
                reportsToLabel: isCopy ? nil : member.reportsTo.flatMap { members[$0]?.label }
            )
        }
        return (head.map { [card($0)] } ?? []) + chart.members.filter { home($0) == area && $0.id != headID }.map(card)
    }

    // MARK: Areas

    func area(_ unit: ChartUnit, depth: Int, folded: Set<String>, visited: Set<String>) -> ChartArea {
        let isFolded = folded.contains(unit.id)
        let seen = visited.union([unit.id])
        let nested = (childrenOf[unit.id] ?? []).filter { !seen.contains($0.id) }
        let role: ChartRole = unit.team == nil ? .department : .team
        return ChartArea(
            unit: unit, depth: depth, isFolded: isFolded,
            isFoldable: !(cardsByArea[unit.id] ?? []).isEmpty || !nested.isEmpty,
            head: unit.head.flatMap { memberByID[$0] }.map { (role, $0.label) },
            runtimeLeadLabel: unit.runtimeLead.map { lead in lead.party.flatMap { memberByID[$0]?.label } ?? lead.name },
            nodes: isFolded ? [] : cards(of: unit.id),
            children: isFolded ? [] : nested.map { area($0, depth: depth + 1, folded: folded, visited: seen) }
        )
    }

    // MARK: Lines

    func lines(folded: Set<String>) -> [ChartLine] {
        var cardsOf: [String: [ChartNode]] = [:]
        for (_, cards) in cardsByArea { for card in cards { cardsOf[card.member.id, default: []].append(card) } }
        var result: [ChartLine] = []
        for areaID in [Self.org] + chart.units.map(\.id) {
            for card in cardsByArea[areaID] ?? [] where !card.isCopy {
                guard let managerID = card.member.reportsTo, let manager = cardsOf[managerID], let target = target(among: manager, from: areaID) else { continue }
                let (from, to) = (anchor(of: card.id, in: areaID, folded: folded), anchor(of: target.id, in: area(of: target.id), folded: folded))
                if from != to { result.append(ChartLine(from: from, to: to)) }
            }
        }
        return result
    }

    /// The manager's card in the nearest area above (or the one) the reporter is in where the manager is drawn, else where they sit.
    private func target(among manager: [ChartNode], from areaID: String) -> ChartNode? {
        var byArea: [String: ChartNode] = [:]
        for card in manager { byArea[area(of: card.id)] = card }
        var at: String? = areaID
        var seen: Set<String> = []
        while let current = at, seen.insert(current).inserted {
            if let found = byArea[current] { return found }
            at = current == Self.org ? nil : parent(of: current)
        }
        return manager.first { !$0.isCopy }
    }

    private func area(of card: String) -> String { String(card.prefix { $0 != "/" }) }

    private func parent(of unit: String) -> String {
        unitByID[unit]?.parent.flatMap { unitByID[$0] == nil ? nil : $0 } ?? Self.org
    }

    /// A line ends on a card, or on the header of the outermost folded unit that hides it.
    private func anchor(of card: String, in areaID: String, folded: Set<String>) -> String {
        var hiding: String?
        var at = areaID
        var seen: Set<String> = []
        while at != Self.org, seen.insert(at).inserted {
            if folded.contains(at) { hiding = at }
            at = parent(of: at)
        }
        return hiding.map(ChartDrawing.header) ?? ChartDrawing.card(card)
    }
}
