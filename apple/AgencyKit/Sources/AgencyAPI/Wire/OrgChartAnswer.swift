import AgencyProtocol
import Foundation

/// `GET /api/orgs/<org>/chart`: the org's chart as the node works it out (`docs/protocol.md`, "The org chart"). The app only draws it: who reports
/// to whom, what a unit holds and what waits in it are the node's, never added up here.
public struct OrgChartAnswer: Decodable, Equatable, Sendable {
    public let org: String
    @Shown public private(set) var label: String
    /// The version of the org definition the chart is worked out from.
    public let version: Int
    /// The org's head (a `ChartMember.id`); `nil` when the org has none.
    public let head: String?
    /// Every unit, a parent before the units in it.
    public let units: [ChartUnit]
    /// Every person and agent drawn.
    public let members: [ChartMember]

    public init(org: String, label: String, version: Int, head: String? = nil, units: [ChartUnit], members: [ChartMember]) {
        self.org = org
        self.label = label
        self.version = version
        self.head = head
        self.units = units
        self.members = members
    }
}

/// An area of the chart: a unit of the org, a team when a harness runs it.
public struct ChartUnit: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    @Shown public private(set) var label: String
    /// The unit it sits in; `nil` for a unit at the top.
    public let parent: String?
    /// The person or agent that heads it (a `ChartMember.id`); `nil` when the unit names none.
    public let head: String?
    /// Set when a harness runs the unit.
    public let team: ChartTeam?
    /// The people and agents in the unit and in every unit under it.
    public let holds: ChartHolds
    /// How many requests wait in the teams of the unit and of every unit under it, as the node knows it; `nil` when the node does not say (no team
    /// below, or a view it has not read), which is not 0.
    public let waiting: Int?
    /// Who the team's runtime names as its lead, when that is not the unit's head.
    public let runtimeLead: ChartRuntimeLead?

    public init(
        id: String, label: String, parent: String? = nil, head: String? = nil, team: ChartTeam? = nil, holds: ChartHolds,
        waiting: Int? = nil, runtimeLead: ChartRuntimeLead? = nil
    ) {
        self.id = id
        self.label = label
        self.parent = parent
        self.head = head
        self.team = team
        self.holds = holds
        self.waiting = waiting
        self.runtimeLead = runtimeLead
    }
}

/// The team that runs a unit, as the definition says.
public struct ChartTeam: Decodable, Equatable, Sendable {
    /// The origin of the node the team runs on.
    public let node: String

    public init(node: String) { self.node = node }
}

/// How many people and agents a unit holds, with the units under it.
public struct ChartHolds: Decodable, Equatable, Sendable {
    public let people: Int
    public let agents: Int

    public init(people: Int, agents: Int) {
        self.people = people
        self.agents = agents
    }
}

/// Who a team's runtime says leads it, when the definition names someone else (or no one). The definition wins; this is for marking the difference.
public struct ChartRuntimeLead: Decodable, Equatable, Sendable {
    /// The lead as the runtime names them.
    @Shown public private(set) var name: String
    /// Their id in the org, when the org knows them by that name.
    public let party: String?

    public init(name: String, party: String? = nil) {
        self.name = name
        self.party = party
    }
}

/// A person or an agent on the chart.
public struct ChartMember: Decodable, Equatable, Sendable, Identifiable {
    public enum Kind: String, OpenWireEnum {
        case person, agent
        /// A kind a newer node names: drawn as a node with no claim to be a person or an agent.
        case unknown
    }

    public let id: String
    @Shown public private(set) var label: String
    public let kind: Kind
    /// The unit it sits in; `nil` for one the org put in no unit, drawn at the top.
    public let unit: String?
    /// Who they report to (a `ChartMember.id`); `nil` for the org's head and for anyone with no head above them.
    public let reportsTo: String?
    /// The units they head, in the order of the units.
    public let heads: [String]

    public init(id: String, label: String, kind: Kind, unit: String? = nil, reportsTo: String? = nil, heads: [String] = []) {
        self.id = id
        self.label = label
        self.kind = kind
        self.unit = unit
        self.reportsTo = reportsTo
        self.heads = heads
    }
}
