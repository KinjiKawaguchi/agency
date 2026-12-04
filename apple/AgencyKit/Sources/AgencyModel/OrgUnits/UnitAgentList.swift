import AgencyAPI
import Foundation

/// An agent of a unit's page, with what the teams' views say of them.
public struct AgentRow: Equatable, Sendable, Identifiable {
    public let member: ChartMember
    /// `nil` when no view that was read names them.
    public let reading: AgentReading?
    public var id: String { member.id }
}

/// What a row says of the agent's state.
public enum AgentStateLine: Equatable, Sendable {
    case state(UnitMember.State, since: Date?)
    /// The teams are still being read: the line is a bar.
    case reading
    /// No view names them, or their state is one this app does not know: it is said, and never drawn as idle.
    case unreadable
}

/// The 状態 tab's list of agents: the unit's agents by what they are doing (`web/src/units/tabs/state/AgentsList.tsx`).
public enum UnitAgentList {
    /// The agents with their readings, the ones working first, then the idle, then the ones not running, then the ones with a state this app does not know, then the ones no view
    /// names; within each the order of the chart.
    public static func rows(of agents: [ChartMember], states: MemberStates) -> [AgentRow] {
        func rank(_ reading: AgentReading?) -> Int {
            guard let reading else { return 4 }
            switch reading.state {
            case .working: return 0
            case .idle: return 1
            case .away: return 2
            case nil: return 3
            }
        }
        return agents.enumerated()
            .map { (index: $0.offset, row: AgentRow(member: $0.element, reading: states.readings[$0.element.id])) }
            .sorted { (rank($0.row.reading), $0.index) < (rank($1.row.reading), $1.index) }
            .map(\.row)
    }

    /// What a row says of the state. A reading that is not there is a bar while the teams are read and "unreadable" after.
    public static func line(of row: AgentRow, isReading: Bool) -> AgentStateLine {
        guard let reading = row.reading else { return isReading ? .reading : .unreadable }
        guard let state = reading.state else { return .unreadable }
        return .state(state, since: reading.since)
    }

    /// When what they are doing began, for a row to say in the fewest words: only for an agent that is working or idle and whose view gave the time. One that is not running, one
    /// whose state is not known and one with no time have none to say, and none is made up.
    public static func shownSince(_ line: AgentStateLine) -> Date? {
        guard case .state(let state, let since) = line, state == .working || state == .idle else { return nil }
        return since
    }
}
