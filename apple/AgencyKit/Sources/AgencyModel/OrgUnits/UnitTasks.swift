import AgencyAPI
import Foundation

/// A team of a unit whose tickets are not in the node's answer: with the reason the node gave, or none when the answer does not name the team at all.
public struct MissingTeam: Equatable, Sendable {
    public let team: String
    public let reason: String?

    public init(team: String, reason: String?) {
        self.team = team
        self.reason = reason
    }
}

/// What the タスク tab draws for a unit: the answer cut to the unit's teams (`web/src/pages/org-chart/model/unitTasks.ts`), the teams of the unit that have no tickets in it, and whether the unit has a team at all.
public struct UnitTasks: Equatable, Sendable {
    /// The teams of the unit that answered, as they answered, in the unit's order.
    public let teams: [TeamTickets]
    /// Every team of the unit whose tickets are not in the answer, in the unit's order: never taken for a team with nothing to do.
    public let unavailable: [MissingTeam]
    /// Whether a harness runs the unit or a unit under it; a unit with none has no tasks to show, which is not an empty board.
    public let hasTeam: Bool
}

/// The tickets of a unit: those of every team that runs in the unit or in a unit under it. Nothing is worked out here that the node or a team's runtime worked out.
public enum UnitTasksScope {
    /// The ids of the teams that run in `unit` and in every unit under it: a unit a harness runs is a team of the same id; the unit first, then its children, deep first.
    public static func teams(of unit: String, in tree: UnitTree) -> [String] {
        UnitSubtree.unitsUnder(unit, in: tree).filter { tree.units[$0]?.team != nil }
    }

    /// The answer cut to `teamIDs`. A team neither list names is missing all the same, with no reason invented: its tasks are not known, and not none.
    public static func tasks(of answer: OrgTicketsAnswer, teams teamIDs: [String]) -> UnitTasks {
        let answered = Dictionary(answer.teams.map { ($0.team, $0) }, uniquingKeysWith: { first, _ in first })
        let reasons = Dictionary(answer.unavailable.map { ($0.team, $0.reason) }, uniquingKeysWith: { first, _ in first })
        var teams: [TeamTickets] = []
        var missing: [MissingTeam] = []
        for id in teamIDs {
            if let found = answered[id] {
                teams.append(found)
            } else {
                missing.append(MissingTeam(team: id, reason: reasons[id]))
            }
        }
        return UnitTasks(teams: teams, unavailable: missing, hasTeam: !teamIDs.isEmpty)
    }
}
