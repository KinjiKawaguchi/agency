import AgencyAPI
import Foundation

/// One line of the chart on a phone: the same tree as the web client draws, as an indented list.
public struct OrgChartRow: Equatable, Sendable, Identifiable {
    public enum Content: Equatable, Sendable {
        /// The box at the top: the account (every org), the org, or the focused department.
        case top(kind: String, name: String, sub: String?)
        /// The box at the top when the chart is focused on a team: the team's box, with the links to the screens on it.
        case focusedTeam(TeamNode)
        case org(OrgNode)
        case department(DepartmentNode)
        case team(TeamNode)
        case person(PersonNode)
        /// An agent of the focused team.
        case agent(AgentNode)
        /// Where the chart of people and agents of an org written in units is drawn, under the org's row, in the chart of every org: that org is not drawn from the
        /// definition's departments and teams, which nest a team that holds teams as its sibling.
        case chart(orgID: String)
    }

    /// How deep the row sits under the top; the phone indents by it.
    public let depth: Int
    public let content: Content
    public let id: String
    /// Where a tap on the row goes: the node it draws, as the root of the chart. `nil` for a row that is not one: the top, a person, an agent.
    public let target: ChartTarget?

    /// The faces a team shows before saying how many more there are.
    public static let facesShown = 6

    /// The rows of the chart of every org, under the account.
    /// - Parameter charted: the orgs that are drawn from the node's chart of people and agents (they are written in units, or the chart is not known yet): each is its
    ///   row and the place of its chart, and nothing of its definition. The others are drawn from their definitions, as before.
    public static func allOrgs(account: String, orgs: [OrgNode], charted: Set<String> = []) -> [OrgChartRow] {
        let top = OrgChartRow(depth: 0, content: .top(kind: Ja.OrgChart.account, name: account, sub: nil), id: "top", target: nil)
        return [top] + orgs.flatMap { node -> [OrgChartRow] in
            let row = OrgChartRow(depth: 1, content: .org(node), id: "org:\(node.id)", target: ChartTarget(org: node.id))
            guard charted.contains(node.id) else { return [row] + rows(of: node.children, depth: 2, in: node.id) }
            return [row, OrgChartRow(depth: 2, content: .chart(orgID: node.id), id: "chart:\(node.id)", target: nil)]
        }
    }

    /// The rows of one org's chart, optionally focused on a department or a team: the team's own are its agents.
    public static func oneOrg(label: String, orgID: String, tree: OneOrgTree) -> [OrgChartRow] {
        let top: Content
        switch tree.focus {
        case .department(let focus)?:
            top = .top(kind: Ja.OrgChart.department, name: focus.department.label, sub: focus.head.map { Ja.OrgChart.ledBy($0.label) } ?? Ja.OrgChart.noHead)
        case .team(let focus)?:
            top = .focusedTeam(focus)
        case nil:
            top = .top(kind: Ja.OrgChart.organization, name: label, sub: nil)
        }
        let below = tree.team.map { agents(of: $0, in: orgID) } ?? rows(of: tree.children, depth: 1, in: orgID)
        return [OrgChartRow(depth: 0, content: top, id: "top", target: nil)] + below
    }

    private static func agents(of team: TeamNode, in org: String) -> [OrgChartRow] {
        team.agents.map { OrgChartRow(depth: 1, content: .agent($0), id: "\(org)/agent:\($0.id)", target: nil) }
    }

    private static func rows(of children: [UnitChild], depth: Int, in org: String) -> [OrgChartRow] {
        children.flatMap { child -> [OrgChartRow] in
            switch child {
            case .department(let node):
                [OrgChartRow(depth: depth, content: .department(node), id: "\(org)/department:\(node.id)", target: ChartTarget(org: org, focus: .unit(node.id)))]
                    + rows(of: node.children, depth: depth + 1, in: org)
            case .team(let node):
                [OrgChartRow(depth: depth, content: .team(node), id: "\(org)/team:\(node.id)", target: ChartTarget(org: org, focus: .team(node.id)))]
            case .person(let node):
                [OrgChartRow(depth: depth, content: .person(node), id: "\(org)/person:\(node.id)", target: nil)]
            }
        }
    }
}

/// How a team's box reads: the overview's signals in the overview's words.
public struct TeamBoxText: Equatable, Sendable {
    public let waiting: String?
    /// `止まっている` or `動いていない`, when the team is stuck or idle.
    public let tag: String?
    public let working: String?
    /// The team could not be read.
    public let unavailable: String?
    public let oldData: String?
    /// The faces: at most six, and how many more there are.
    public let faces: [AgentNode]
    public let more: String?

    public init(node: TeamNode, now: Date = Date()) {
        waiting = node.signals.flatMap { $0.mine > 0 ? Ja.Overview.waitingForYou($0.mine) : nil }
        tag = node.signals.flatMap { Ja.Overview.tag($0.attention) }.flatMap { node.signals?.attention == .mine ? nil : $0 }
        working = node.signals.map { $0.participants == 0 ? Ja.Overview.noParticipants : Ja.Overview.working($0.working, of: $0.participants) }
        unavailable = node.signals == nil && !node.isLoading ? Ja.OrgChart.teamUnavailable : nil
        oldData = node.team.flatMap { team in
            if case .replica(_, _, let error) = team.source, error != nil { Ja.OrgChart.oldData } else { nil }
        }
        faces = Array(node.agents.prefix(OrgChartRow.facesShown))
        more = node.agents.count > OrgChartRow.facesShown ? Ja.OrgChart.moreAgents(node.agents.count - OrgChartRow.facesShown) : nil
    }
}
