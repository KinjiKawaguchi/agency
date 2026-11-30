import AgencyProtocol
import Foundation

/// What the desk says of the team it was asked to show only: it is shown alone, or the account has no such team.
public enum DeskScope: Equatable, Sendable {
    /// Every team: nothing was asked.
    case all
    /// A team was asked for and the first read is not over: it may be the one still being read, so the desk draws its loading state and not another team's requests, and
    /// says nothing yet.
    case reading
    /// Only this team, named as its view names it (its id when it could not be read now).
    case team(label: String)
    /// The account has no team with this id: every team is shown, and the desk says so. The id is the one asked for, shown without what can reorder it.
    case missing(id: String)
}

extension DeskStore {
    /// How the desk reads a request to show only `scope`. A team the account lists but could not be read now is the account's all the same.
    public func scope(_ scope: TeamScope?) -> DeskScope {
        guard let scope else { return .all }
        if let team = teams.first(where: { $0.view.org == scope.org && $0.view.team == scope.team }) { return .team(label: team.view.label) }
        if teamFailures[scope.key] != nil { return .team(label: NodeLabel.shown(scope.team)) }
        // A team not read yet is not a team that is not there: "missing" is said only once every team has answered.
        return hasAnswered ? .missing(id: NodeLabel.shown(scope.team)) : .reading
    }

    /// The pile for `scope`: the team's requests, and the whole pile only when the account has no such team (never an empty one for a team that is not there, and never
    /// another team's requests while the team asked for is still being read).
    public func scopedItems(_ scope: TeamScope?) -> [DeskItem] {
        guard let scope else { return items }
        if case .missing = self.scope(scope) { return items }
        return items.filter { $0.org == scope.org && $0.team == scope.team }
    }

    /// The changes to sign for `scope`: a change belongs to an org and not to a team, so a desk opened on one team shows those of that team's org,
    /// and the whole list when the account has no such team.
    public func scopedSignatures(_ scope: TeamScope?) -> [RootChangeNotice.Item] {
        guard let scope else { return signatures }
        if case .missing = self.scope(scope) { return signatures }
        return signatures.filter { $0.orgID == scope.org }
    }

    /// What the pile says of itself, for the same teams as the pile.
    public func scopedSituation(_ scope: TeamScope?) -> Situation {
        guard let scope else { return situation }
        if case .missing = self.scope(scope) { return situation }
        return Situation(
            teams: teams.filter { $0.view.org == scope.org && $0.view.team == scope.team },
            items: scopedItems(scope)
        )
    }
}
