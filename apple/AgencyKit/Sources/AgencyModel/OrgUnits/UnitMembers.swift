import AgencyAPI
import Foundation

/// A person or an agent drawn under a unit of the tree, or under the org itself: who they are, whether they head the place, whether they are drawn there only because
/// they head it, the state the teams' views give them, and the conversation with them.
public struct UnitMember: Equatable, Sendable, Identifiable {
    /// What the team's runtime says they are doing. A state it did not give is no state here: it is never drawn as idle.
    public enum State: Equatable, Sendable {
        case working, idle, away

        /// The mark that tells it: working a filled dot, idle a ring, away a dashed ring.
        public var mark: StateMarkName {
            switch self {
            case .working: .working
            case .idle: .idle
            case .away: .away
            }
        }
    }

    public let member: ChartMember
    /// They head this place (the unit's head, or the org's head under the org).
    public let isLead: Bool
    /// Drawn here because they head the place, not because they sit in it: the head of a unit that sits in another unit, or in none. The screen tags it 「兼務」.
    public let isCopy: Bool
    /// The unit they sit in, said on a copy; `nil` for a member who is not a copy and for one the org put in no unit.
    public let sitsIn: ChartUnit?
    /// `nil` when the teams' views do not say: no view was read, the node did not say which participant they are, or the state is one this app does not know.
    public let state: State?
    /// The conversation with an agent that `GET /api/conversations` lists, which a talk bubble opens; `nil` for everyone else.
    public let talk: TalkableAgent?
    /// A member heading two places is drawn in both, so the place is part of the identity.
    public let place: String
    public var id: String { "\(place)/\(member.id)" }
}

/// What the teams' views say each org agent and each org person is doing, by the join the node makes (`agentParties`, `personParties`): an agent by its id, a person by the team
/// the node says their state is read from (`ChartMember.team`) and their id. A member the node does not link has no entry, so no state is drawn for them: unknown, never idle.
public struct MemberStates: Equatable, Sendable {
    public var agents: [String: UnitMember.State]
    /// What the teams' views say of each org agent, with since when and the line the team's runtime gives: an agent whose participant is in a view that was read has an entry, even with no
    /// state this app knows (`state` is then `nil`).
    public var readings: [String: AgentReading]
    /// The team's id, then the person's id.
    public var persons: [String: [String: UnitMember.State]]

    public init(agents: [String: UnitMember.State] = [:], persons: [String: [String: UnitMember.State]] = [:], readings: [String: AgentReading] = [:]) {
        self.agents = agents
        self.persons = persons
        self.readings = readings
    }

    /// Adds what another team's view says: the agents by their ids, the persons under their team.
    public mutating func merge(_ other: MemberStates) {
        agents.merge(other.agents) { _, new in new }
        readings.merge(other.readings) { _, new in new }
        for (team, states) in other.persons { persons[team, default: [:]].merge(states) { _, new in new } }
    }

    /// The state of one member: an agent's by its id; a person's only from the view of the team the node names for them, so that a person named in another team's view is not
    /// taken for them. `nil` for a member of a kind this app does not know.
    public func state(of member: ChartMember) -> UnitMember.State? {
        switch member.kind {
        case .agent: agents[member.id]
        case .person: member.team.flatMap { persons[$0]?[member.id] }
        case .unknown: nil
        }
    }
}

/// The people and agents under a unit, and under the org itself: the place's head first (sitting there or not), then whoever sits there in the order the chart gave.
public enum UnitMembers {
    /// The place that is the org's own, for the people the org put in no unit and the org's head. It is no unit's id (the web's `ORG` is the same empty id), so a unit
    /// called `org` is a unit like any other.
    public static let orgPlace = ""

    /// The people and agents of one unit.
    /// - Parameters:
    ///   - states: each org agent's and person's state, as `states(from:)` makes it from the teams' views.
    ///   - talkAgent: the conversation of an org agent (`ChartMember.id`), as the list of conversations has it.
    public static func members(of unit: ChartUnit, in chart: OrgChartAnswer, states: MemberStates, talkAgent: (String) -> TalkableAgent?) -> [UnitMember] {
        place(unit.id, head: unit.head, in: chart, states: states, talkAgent: talkAgent)
    }

    /// The people and agents of the org itself: its head, then the members the org put in no unit.
    public static func members(ofOrgIn chart: OrgChartAnswer, states: MemberStates, talkAgent: (String) -> TalkableAgent?) -> [UnitMember] {
        place(orgPlace, head: chart.head, in: chart, states: states, talkAgent: talkAgent)
    }

    /// The people and agents of every place at once, by place (a unit's id, or `orgPlace`): what `members(of:in:states:talkAgent:)` and `members(ofOrgIn:states:talkAgent:)` give for
    /// each, made in one pass over the chart's members instead of one for each place.
    public static func all(in chart: OrgChartAnswer, states: MemberStates, talkAgent: (String) -> TalkableAgent?) -> [String: [UnitMember]] {
        let units = Dictionary(chart.units.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let byID = Dictionary(chart.members.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        var sitting: [String: [ChartMember]] = [:]
        for member in chart.members { sitting[member.unit ?? orgPlace, default: []].append(member) }
        var grouped: [String: [UnitMember]] = [:]
        let heads = chart.units.map { ($0.id, $0.head) } + [(orgPlace, chart.head)]
        for (place, headID) in heads where grouped[place] == nil {
            grouped[place] = cards(place: place, head: headID.flatMap { byID[$0] }, sitting: sitting[place, default: []], units: units, states: states, talkAgent: talkAgent)
        }
        return grouped
    }

    private static func place(
        _ place: String, head headID: String?, in chart: OrgChartAnswer, states: MemberStates, talkAgent: (String) -> TalkableAgent?
    ) -> [UnitMember] {
        let units = Dictionary(chart.units.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        let head = headID.flatMap { id in chart.members.first { $0.id == id } }
        let sitting = chart.members.filter { ($0.unit ?? orgPlace) == place }
        return cards(place: place, head: head, sitting: sitting, units: units, states: states, talkAgent: talkAgent)
    }

    /// The head is drawn first wherever they sit; then whoever sits in the place, in the order the chart gave.
    private static func cards(
        place: String, head: ChartMember?, sitting: [ChartMember], units: [String: ChartUnit], states: MemberStates, talkAgent: (String) -> TalkableAgent?
    ) -> [UnitMember] {
        func card(_ member: ChartMember) -> UnitMember {
            let isCopy = (member.unit ?? orgPlace) != place
            return UnitMember(
                member: member, isLead: member.id == head?.id, isCopy: isCopy, sitsIn: isCopy ? member.unit.flatMap { units[$0] } : nil,
                state: states.state(of: member), talk: member.kind == .agent ? talkAgent(member.id) : nil, place: place
            )
        }
        return (head.map { [card($0)] } ?? []) + sitting.filter { $0.id != head?.id }.map(card)
    }

    /// The states of the org's agents and people from the teams' views: the participant the node names as the agent (`agentParties`) or as the person (`personParties`), and what
    /// the runtime says of them. A member with no link, no participant in the view, or a state this app does not know has no entry. The viewer, whom a team addresses by a name of its own,
    /// has the state of that participant where no entry names them (`PersonParticipant`), as on their page.
    /// - Parameter viewer: the org person who is the viewer (`OrgChartAnswer.viewer`); `nil` where the chart is not read or does not say.
    public static func states(from snapshots: [TeamSnapshot], viewer: String? = nil) -> MemberStates {
        var states = MemberStates()
        for snapshot in snapshots {
            for party in snapshot.agentParties ?? [] {
                guard let participant = snapshot.view.people.first(where: { $0.id == party.name }) else { continue }
                let state = state(of: participant)
                states.readings[party.id] = AgentReading(state: state, since: participant.since?.date, note: participant.status)
                if let state { states.agents[party.id] = state }
            }
            for person in PersonParticipant.candidates(in: snapshot, viewer: viewer) {
                guard let participant = PersonParticipant.of(person, in: snapshot, viewer: viewer), let state = state(of: participant) else { continue }
                states.persons[snapshot.view.team, default: [:]][person] = state
            }
        }
        return states
    }

    private static func state(of person: PersonStatus) -> UnitMember.State? {
        switch person.state {
        case .working: .working
        case .idle: .idle
        case .away: .away
        case .unknown: nil
        }
    }
}
