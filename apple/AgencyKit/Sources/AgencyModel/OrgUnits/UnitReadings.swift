import AgencyAPI
import Foundation

/// What the readings of the aims on a unit's goal tab say (`ReadingsSection.tsx`, `UnitReadings` in `GoalTab.tsx`): the readings of the teams that run in the unit and under it, by team,
/// in the order of the answer, each with how its KPI stood before and after the work shipped. They are the owner's like the numbers: for anyone else there is no section at all.
public enum UnitReadings {
    /// The readings of one team.
    public struct Team: Equatable, Identifiable, Sendable {
        public let id: String
        /// "App チーム": the unit's label where the chart has one for the team, and the team's id where it has not.
        public let heading: String
        public let rows: [ReadingLine]
        /// The titles of the works the rows are about, by reference: a work that cannot be told apart from another is named by its title.
        public let titles: [String: String]

        /// The line that names the works that cannot be told apart from `row`.
        public func overlap(of row: ReadingLine) -> String? { row.overlap(titleOf: { titles[$0] ?? $0 }) }
    }

    /// What the section draws.
    public enum Body: Equatable, Sendable {
        /// Not the viewer's, or not served: no heading, no bar, no sentence.
        case hidden
        /// The node has not answered: the heading and the lead, and a bar where the teams go.
        case loading
        /// The readings could not be read: said once, with no heading.
        case unread
        /// None of the unit's teams has an aim.
        case none
        case teams([Team])
    }

    /// The section of the unit's goal tab. `teamIDs` are the teams that run in the unit and under it; `labels` are the chart's unit labels by id.
    public static func body(of readings: OrgReadings?, access: TabAccess, teamIDs: [String], labels: [String: String]) -> Body {
        switch access {
        case .none: return .hidden
        case .loading: return .loading
        case .unknown: return .unread
        case .available: break
        }
        switch readings {
        case nil: return .loading
        case .unavailable?: return .hidden
        case .failed?: return .unread
        case .lines(let lines)?:
            let scoped = lines.filter { teamIDs.contains($0.teamID) }
            var order: [String] = []
            for line in scoped where !order.contains(line.teamID) { order.append(line.teamID) }
            if order.isEmpty { return .none }
            let titles = Dictionary(scoped.map { ($0.epicRef, $0.epic) }, uniquingKeysWith: { first, _ in first })
            return .teams(order.map { id in
                Team(id: id, heading: Ja.Outcomes.Readings.team(labels[id] ?? id), rows: scoped.filter { $0.teamID == id }, titles: titles)
            })
        }
    }
}

extension OutcomesStore {
    /// The readings of the aims of `unit`'s teams in `org`.
    public func unitReadings(of org: String, unit: String, tree: UnitTree, labels: [String: String]) -> UnitReadings.Body {
        UnitReadings.body(
            of: orgs.first { $0.id == org }?.readings, access: resultsAccess(of: org), teamIDs: UnitTasksScope.teams(of: unit, in: tree), labels: labels
        )
    }
}
