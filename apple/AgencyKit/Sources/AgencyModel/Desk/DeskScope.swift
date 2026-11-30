import AgencyProtocol
import Foundation

/// What the desk says of the team it was asked to show only: it is shown alone, or the account has no such team.
public enum DeskScope: Equatable, Sendable {
    /// Every team: nothing was asked, or the list of teams is not read yet (nothing is filtered, and nothing is said, until it is).
    case all
    /// Only this team, named as its view names it (its id when it could not be read now).
    case team(label: String)
    /// The account has no team with this id: every team is shown, and the desk says so. The id is the one asked for, shown without what can reorder it.
    case missing(id: String)
}

extension DeskStore {
    /// How the desk reads a request to show only `scope`. A team the account lists but could not be read now is the account's all the same.
    public func scope(_ scope: TeamScope?) -> DeskScope {
        guard let scope, hasAnswered else { return .all }
        if let team = teams.first(where: { $0.view.org == scope.org && $0.view.team == scope.team }) { return .team(label: team.view.label) }
        if teamFailures[scope.key] != nil { return .team(label: NodeLabel.shown(scope.team)) }
        return .missing(id: NodeLabel.shown(scope.team))
    }

    /// The pile for `scope`: the team's requests when the account has the team, and the whole pile otherwise (never an empty one for a team that is not there).
    public func scopedItems(_ scope: TeamScope?) -> [DeskItem] {
        guard let scope, case .team = self.scope(scope) else { return items }
        return items.filter { $0.org == scope.org && $0.team == scope.team }
    }

    /// What the pile says of itself, for the same teams as the pile.
    public func scopedSituation(_ scope: TeamScope?) -> Situation {
        guard let scope, case .team = self.scope(scope) else { return situation }
        return Situation(
            teams: teams.filter { $0.view.org == scope.org && $0.view.team == scope.team },
            items: scopedItems(scope)
        )
    }
}
