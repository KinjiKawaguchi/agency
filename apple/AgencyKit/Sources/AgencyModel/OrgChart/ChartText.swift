import AgencyAPI
import Foundation

extension ChartRole {
    /// What the area's kind calls its head.
    var word: String {
        switch self {
        case .organization: Ja.OrgChart.People.orgHead
        case .department: Ja.OrgChart.People.unitHead
        case .team: Ja.OrgChart.People.teamHead
        }
    }
}

/// How a node of the chart reads: what it is in its area, and what is to be said of it.
public struct ChartNodeText: Equatable, Sendable {
    /// What they are here: the head of the area as its kind says (組織の長, 部長, リーダー), else what kind of one they are; nothing for a kind this
    /// app does not know.
    public let role: String?
    /// That they head more than one area (「2 つを兼務」).
    public let alsoHeads: String?
    /// That a head is an AI agent, where they are, for a copy, and who they report to, where they sit.
    public let notes: [String]

    public init(_ node: ChartNode) {
        let kind: String? = switch node.member.kind {
        case .person: Ja.OrgChart.People.orgMember
        case .agent: Ja.OrgChart.People.agent
        case .unknown: nil
        }
        role = node.role?.word ?? kind
        alsoHeads = node.headsCount > 1 ? Ja.OrgChart.People.alsoHeads(node.headsCount) : nil
        notes = [
            node.role != nil && node.member.kind == .agent ? Ja.OrgChart.People.agent : nil,
            node.sitsIn.map(Ja.OrgChart.People.sitsIn),
            node.reportsToLabel.map(Ja.OrgChart.People.reportsTo),
        ].compactMap { $0 }
    }

    /// What a screen reader says of the node.
    public func summary(of node: ChartNode) -> String {
        ([node.member.label, role, alsoHeads] + notes).compactMap { $0 }.joined(separator: "、")
    }
}

/// How an area of the chart reads: its kind and head, what it holds and what waits in it, and the mark of a team whose runtime names another lead.
public struct ChartAreaText: Equatable, Sendable {
    /// 部署, or チーム when a team runs it.
    public let kind: String
    /// 「部長: Alice」, 「リーダー: …」, or that the unit has none.
    public let head: String
    public let holds: String
    /// Said only when the node says it: a unit with no number is not "0 waiting".
    public let waiting: String?
    public let runtimeLead: String?
    public let isTeam: Bool
    /// What a screen reader says of the area.
    public let summary: String

    public init(_ area: ChartArea) {
        self.init(unit: area.unit, head: area.head, runtimeLeadLabel: area.runtimeLeadLabel)
    }

    /// The unit the chart is rooted at reads as an area does; the org the chart is rooted at has no such text.
    public init?(_ root: ChartRoot) {
        guard let unit = root.unit else { return nil }
        self.init(unit: unit, head: root.head, runtimeLeadLabel: root.runtimeLeadLabel)
    }

    private init(unit: ChartUnit, head: (role: ChartRole, label: String)?, runtimeLeadLabel: String?) {
        isTeam = unit.team != nil
        kind = isTeam ? Ja.OrgChart.team : Ja.OrgChart.department
        self.head = head.map { Ja.OrgChart.People.head($0.role.word, $0.label) } ?? Ja.OrgChart.People.noHead
        holds = Ja.OrgChart.People.holds(people: unit.holds.people, agents: unit.holds.agents)
        waiting = unit.waiting.map(Ja.OrgChart.People.waiting)
        runtimeLead = runtimeLeadLabel.map(Ja.OrgChart.People.runtimeLead)
        summary = [unit.label, kind, self.head, holds, waiting, runtimeLead].compactMap { $0 }.joined(separator: "、")
    }
}
