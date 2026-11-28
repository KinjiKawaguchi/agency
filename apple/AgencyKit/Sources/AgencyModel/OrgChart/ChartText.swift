import AgencyAPI
import Foundation

/// How a node of the chart reads: who it is and the marks it carries, in the chart's words.
public struct ChartNodeText: Equatable, Sendable {
    /// What kind of one it is: a member of the org, or an AI agent; nothing for a kind this app does not know.
    public let caption: String?
    /// 組織の長, 部長 or リーダー for the one the area is the head's, and the units it heads besides.
    public let marks: [String]
    public let reportsTo: String?

    /// - Parameters:
    ///   - isTeam: the area the node is drawn in is a team's.
    public init(_ node: ChartNode, isTeam: Bool) {
        switch node.member.kind {
        case .person: caption = Ja.OrgChart.People.orgMember
        case .agent: caption = Ja.OrgChart.People.agent
        case .unknown: caption = nil
        }
        var marks: [String] = []
        if node.isOrgHead { marks.append(Ja.OrgChart.People.orgHead) }
        if node.isHeadOfArea { marks.append(isTeam ? Ja.OrgChart.People.teamHead : Ja.OrgChart.People.unitHead) }
        if node.headsCount > 1 { marks.append(Ja.OrgChart.People.alsoHeads(node.headsCount)) }
        self.marks = marks
        reportsTo = node.reportsToLabel.map(Ja.OrgChart.People.reportsTo)
    }
}

/// How an area of the chart reads: what it holds and what waits in it, and the mark of a team whose runtime names another lead.
public struct ChartAreaText: Equatable, Sendable {
    public let holds: String
    /// Said only when the node says it: a unit with no number is not "0 waiting".
    public let waiting: String?
    public let runtimeLead: String?
    public let isTeam: Bool
    /// What a screen reader says of the area.
    public let summary: String

    public init(_ area: ChartArea) {
        isTeam = area.unit.team != nil
        holds = Ja.OrgChart.People.holds(people: area.unit.holds.people, agents: area.unit.holds.agents)
        waiting = area.unit.waiting.map(Ja.OrgChart.People.waiting)
        runtimeLead = area.runtimeLeadLabel.map(Ja.OrgChart.People.runtimeLead)
        summary = ([area.unit.label, isTeam ? Ja.OrgChart.team : nil, holds, waiting, runtimeLead]).compactMap { $0 }.joined(separator: "、")
    }
}
