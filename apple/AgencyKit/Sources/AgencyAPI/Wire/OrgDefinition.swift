import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>`: the org's signed definition, as far as a screen draws it: its departments, its members
/// and the teams placed in them. Keys, devices and versions are not read here.
public struct OrgDefinition: Decodable, Equatable, Sendable {
    public let org: String
    @Shown public private(set) var label: String
    public let departments: [OrgDepartment]
    public let people: [OrgMember]
    public let teams: [TeamPlace]
    /// Every KPI of the org; the chart lists only those a target names. `nil` when the definition lists none.
    public let kpis: [Kpi]?

    public init(org: String, label: String, departments: [OrgDepartment], people: [OrgMember], teams: [TeamPlace], kpis: [Kpi]? = nil) {
        self.kpis = kpis
        self.org = org
        self.label = label
        self.departments = departments
        self.people = people
        self.teams = teams
    }
}

/// A unit of the org that groups members and teams, with an optional parent and an optional head (a member).
public struct OrgDepartment: Decodable, Equatable, Sendable {
    public let id: String
    @Shown public private(set) var label: String
    public let parent: String?
    public let head: String?

    public init(id: String, label: String, parent: String? = nil, head: String? = nil) {
        self.id = id
        self.label = label
        self.parent = parent
        self.head = head
    }
}

/// An account's seat in the org (`Person` in the protocol).
public struct OrgMember: Decodable, Equatable, Sendable {
    /// `member` reads and answers; `answerer` only answers.
    public enum Role: String, OpenWireEnum { case member, answerer, unknown }

    public let id: String
    @Shown public private(set) var label: String
    public let account: String
    public let department: String?
    public let role: Role

    public init(id: String, label: String, account: String, department: String? = nil, role: Role = .member) {
        self.id = id
        self.label = label
        self.account = account
        self.department = department
        self.role = role
    }
}

/// A team and the node it runs on.
public struct TeamPlace: Decodable, Equatable, Sendable {
    public let id: String
    @Shown public private(set) var label: String
    public let department: String?
    public let node: String
    /// What the org intends for the team, as far as a screen draws it: the aims. `nil` when the definition states nothing for the team.
    public let plan: TeamPlanAims?

    public init(id: String, label: String, department: String? = nil, node: String = "", plan: TeamPlanAims? = nil) {
        self.plan = plan
        self.id = id
        self.label = label
        self.department = department
        self.node = node
    }
}

/// What a team's plan says of its aims, as far as the detail of a project draws it: what its epics are meant to move. The allocation and the weekly spend are `OrgPlans`'.
public struct TeamPlanAims: Decodable, Equatable, Sendable {
    /// Each epic paired with a KPI the org states, in the order of the plan; `nil` when the plan states none.
    public let aims: [TeamAim]?

    public init(aims: [TeamAim]? = nil) { self.aims = aims }
}

/// What a team's plan says an epic is meant to move.
public struct TeamAim: Decodable, Equatable, Sendable {
    /// The epic's item reference, as the board gave it.
    public let epic: String
    /// The id of a KPI of the org.
    public let kpi: String

    public init(epic: String, kpi: String) {
        self.epic = epic
        self.kpi = kpi
    }
}
