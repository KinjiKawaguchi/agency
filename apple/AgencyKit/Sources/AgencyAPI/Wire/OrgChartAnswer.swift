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
    /// The member the reader is (`ChartMember.id`), as the node places the account on the chart; `nil` when the account has no member and for a node that does not say, which marks no one.
    public let viewer: String?
    /// Every unit, a parent before the units in it.
    public let units: [ChartUnit]
    /// Every person and agent drawn.
    public let members: [ChartMember]
    /// The KPIs that a target of the chart names, in the definition's order, so that a target is said in its KPI's unit; `nil` when no unit has a target and for a node that
    /// does not say. The KPIs' numbers are not in the chart: they are the owner's (`Outcomes`).
    public let kpis: [Kpi]?
    /// How the org is written: `2` when in units. `nil` when the node does not say (an older node), which is read as 1.
    public let shape: ChartShape?
    /// The places no one has taken yet, in the definition's order (`docs/protocol.md`, "The org chart"); empty when the org has none. `nil` when the node does not say (an older
    /// node, or a reader who may not see them), which is not "no seats".
    public let seats: [ChartSeat]?

    public init(
        org: String, label: String, version: Int, head: String? = nil, viewer: String? = nil, units: [ChartUnit], members: [ChartMember], kpis: [Kpi]? = nil, shape: Int? = nil,
        seats: [ChartSeat]? = nil
    ) {
        self.org = org
        self.label = label
        self.version = version
        self.head = head
        self.viewer = viewer
        self.units = units
        self.members = members
        self.kpis = kpis
        self.shape = shape.map(ChartShape.init(number:))
        self.seats = seats
    }

    /// Whether the chart is the one to draw: only an org written in units, where the node's agents sit in the units. An org written in
    /// departments (shape 1), or one whose shape the node does not say, is drawn from its definition, which shows the agents of each team.
    public var isInUnits: Bool { shape?.number == ChartShape.units }
}

/// How an org is written, as the node names it. A form the app does not read is no number, never a failure to read the chart.
public struct ChartShape: Decodable, Equatable, Sendable {
    /// The shape of an org written in units.
    public static let units = 2

    public let number: Int?

    public init(number: Int?) { self.number = number }

    public init(from decoder: any Decoder) throws {
        number = try? decoder.singleValueContainer().decode(Int.self)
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
    /// The unit's own targets, in the definition's order; `nil` when it has none and for a node older than the field, which a screen cannot tell apart.
    public let targets: [ChartTarget]?

    public init(
        id: String, label: String, parent: String? = nil, head: String? = nil, team: ChartTeam? = nil, holds: ChartHolds,
        waiting: Int? = nil, runtimeLead: ChartRuntimeLead? = nil, targets: [ChartTarget]? = nil
    ) {
        self.id = id
        self.label = label
        self.parent = parent
        self.head = head
        self.team = team
        self.holds = holds
        self.waiting = waiting
        self.runtimeLead = runtimeLead
        self.targets = targets
    }
}

/// A value that a KPI of the org should reach by a deadline (`units[].targets[]`). The definition holds the value as decimal text, which is never a JSON number.
public struct ChartTarget: Decodable, Equatable, Sendable {
    /// The id of a KPI the chart lists.
    public let kpi: String
    /// The figure in the KPI's own unit, as the decimal text the definition holds.
    @Shown public private(set) var value: String
    /// The deadline: a calendar day `YYYY-MM-DD`, the end of which the target is for.
    @Shown public private(set) var by: String

    public init(kpi: String, value: String, by: String) {
        self.kpi = kpi
        self.value = value
        self.by = by
    }
}

/// The team that runs a unit, as the definition says.
public struct ChartTeam: Decodable, Equatable, Sendable {
    /// The origin of the node the team runs on.
    public let node: String
    /// Who may write to the team's agents, as the definition says; `nil` when it says nothing, which is not "the hardware only" (the team's node then decides).
    public let talkCustody: [Custody]?

    public init(node: String, talkCustody: [Custody]? = nil) {
        self.node = node
        self.talkCustody = talkCustody
    }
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

/// A place in the org that has a name and that no one has taken yet (`seats[]`). It is not a member: it has no account, so it answers nothing and opens nothing.
public struct ChartSeat: Decodable, Equatable, Sendable, Identifiable {
    public let id: String
    @Shown public private(set) var label: String
    /// The unit it is placed in; `nil` for one placed in no unit, drawn at the top.
    public let unit: String?

    public init(id: String, label: String, unit: String? = nil) {
        self.id = id
        self.label = label
        self.unit = unit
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
    /// The team whose view says what they are doing, as the node works it out: for a person the nearest unit at or above theirs that has a team, for an agent its own unit when
    /// that has a team. `nil` for a member in no team, whose state is unknown and never idle.
    public let team: String?

    public init(id: String, label: String, kind: Kind, unit: String? = nil, reportsTo: String? = nil, heads: [String] = [], team: String? = nil) {
        self.id = id
        self.label = label
        self.kind = kind
        self.unit = unit
        self.reportsTo = reportsTo
        self.heads = heads
        self.team = team
    }
}
