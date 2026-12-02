import AgencyAPI
import Foundation

/// A person or an agent under a unit of the tree: who they are, whether they lead the unit, the state the team's view gives them, and the conversation with them.
public struct UnitMember: Equatable, Sendable, Identifiable {
    /// What the team's runtime says they are doing. A state it did not give is no state here: it is never drawn as idle.
    public enum State: Equatable, Sendable { case working, idle, away }

    public let member: ChartMember
    public let isLead: Bool
    /// `nil` when the team's view does not say: no view was read, the member is not an agent of it (the node gives no link for a person), or the state is one
    /// this app does not know.
    public let state: State?
    /// The conversation with an agent that `GET /api/conversations` lists, which a talk bubble opens; `nil` for everyone else.
    public let talk: TalkableAgent?
    public var id: String { member.id }
}

/// The people and agents under a unit: the ones the org puts in it, the lead first, each with the state the team's view gives and the conversation the node lists.
public enum UnitMembers {
    /// - Parameters:
    ///   - snapshot: the view of the team that runs the unit (a unit's id is its team's id), when it was read.
    ///   - talkAgent: the conversation of an org agent (`ChartMember.id`), as the list of conversations has it.
    public static func members(of unit: ChartUnit, in chart: OrgChartAnswer, snapshot: TeamSnapshot?, talkAgent: (String) -> TalkableAgent?) -> [UnitMember] {
        let own = chart.members.filter { $0.unit == unit.id }
        let lead = own.first { $0.id == unit.head }
        let others = own.filter { $0.id != unit.head }
        return ((lead.map { [$0] } ?? []) + others).map { member in
            UnitMember(
                member: member, isLead: member.id == unit.head, state: state(of: member, in: snapshot),
                talk: member.kind == .agent ? talkAgent(member.id) : nil
            )
        }
    }

    /// The state of an agent of the org from the team's view: the participant the node names as the agent (`agentParties`), and what the runtime says of them.
    static func state(of member: ChartMember, in snapshot: TeamSnapshot?) -> UnitMember.State? {
        guard member.kind == .agent, let snapshot, let party = snapshot.agentParties?.first(where: { $0.id == member.id }),
              let person = snapshot.view.people.first(where: { $0.id == party.name })
        else { return nil }
        switch person.state {
        case .working: return .working
        case .idle: return .idle
        case .away: return .away
        case .unknown: return nil
        }
    }
}
