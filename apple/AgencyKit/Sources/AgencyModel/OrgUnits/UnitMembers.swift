import AgencyAPI
import Foundation

/// A person or an agent drawn under a unit of the tree, or under the org itself: who they are, whether they head the place, whether they are drawn there only because
/// they head it, the state the teams' views give them, and the conversation with them.
public struct UnitMember: Equatable, Sendable, Identifiable {
    /// What the team's runtime says they are doing. A state it did not give is no state here: it is never drawn as idle.
    public enum State: Equatable, Sendable { case working, idle, away }

    public let member: ChartMember
    /// They head this place (the unit's head, or the org's head under the org).
    public let isLead: Bool
    /// Drawn here because they head the place, not because they sit in it: the head of a unit that sits in another unit, or in none. The screen tags it 「兼務」.
    public let isCopy: Bool
    /// The unit they sit in, said on a copy; `nil` for a member who is not a copy and for one the org put in no unit.
    public let sitsIn: ChartUnit?
    /// `nil` when the teams' views do not say: no view was read, the member is not an agent of one, or the state is one this app does not know.
    public let state: State?
    /// The conversation with an agent that `GET /api/conversations` lists, which a talk bubble opens; `nil` for everyone else.
    public let talk: TalkableAgent?
    /// A member heading two places is drawn in both, so the place is part of the identity.
    public let place: String
    public var id: String { "\(place)/\(member.id)" }
}

/// The people and agents under a unit, and under the org itself: the place's head first (sitting there or not), then whoever sits there in the order the chart gave.
public enum UnitMembers {
    /// The place that is the org's own, for the people the org put in no unit and the org's head. It is no unit's id (the web's `ORG` is the same empty id), so a unit
    /// called `org` is a unit like any other.
    public static let orgPlace = ""

    /// The people and agents of one unit.
    /// - Parameters:
    ///   - states: each org agent's state, as `states(from:)` makes it from the teams' views.
    ///   - talkAgent: the conversation of an org agent (`ChartMember.id`), as the list of conversations has it.
    public static func members(of unit: ChartUnit, in chart: OrgChartAnswer, states: [String: UnitMember.State], talkAgent: (String) -> TalkableAgent?) -> [UnitMember] {
        place(unit.id, head: unit.head, in: chart, states: states, talkAgent: talkAgent)
    }

    /// The people and agents of the org itself: its head, then the members the org put in no unit.
    public static func members(ofOrgIn chart: OrgChartAnswer, states: [String: UnitMember.State], talkAgent: (String) -> TalkableAgent?) -> [UnitMember] {
        place(orgPlace, head: chart.head, in: chart, states: states, talkAgent: talkAgent)
    }

    private static func place(
        _ place: String, head headID: String?, in chart: OrgChartAnswer, states: [String: UnitMember.State], talkAgent: (String) -> TalkableAgent?
    ) -> [UnitMember] {
        let units = Dictionary(chart.units.map { ($0.id, $0) }, uniquingKeysWith: { first, _ in first })
        func card(_ member: ChartMember) -> UnitMember {
            let isCopy = (member.unit ?? orgPlace) != place
            return UnitMember(
                member: member, isLead: member.id == headID, isCopy: isCopy, sitsIn: isCopy ? member.unit.flatMap { units[$0] } : nil,
                state: member.kind == .agent ? states[member.id] : nil, talk: member.kind == .agent ? talkAgent(member.id) : nil, place: place
            )
        }
        // The head is drawn first wherever they sit; then whoever sits in the place.
        let head = headID.flatMap { id in chart.members.first { $0.id == id } }
        let others = chart.members.filter { ($0.unit ?? orgPlace) == place && $0.id != headID }
        return (head.map { [card($0)] } ?? []) + others.map(card)
    }

    /// Each org agent's state from the teams' views: the participant the node names as the agent (`agentParties`), and what the runtime says of them. An agent with no link,
    /// no participant in the view, or a state this app does not know has no entry.
    public static func states(from snapshots: [TeamSnapshot]) -> [String: UnitMember.State] {
        var states: [String: UnitMember.State] = [:]
        for snapshot in snapshots {
            for party in snapshot.agentParties ?? [] {
                guard let person = snapshot.view.people.first(where: { $0.id == party.name }), let state = state(of: person) else { continue }
                states[party.id] = state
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
