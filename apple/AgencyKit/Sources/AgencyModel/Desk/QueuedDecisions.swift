import AgencyAPI
import Foundation

/// What the decision log says is still on its way: the requests an entry that the node holds as `queued` answers, which must not come back to the pile before the team has applied them.
public enum QueuedDecisions {
    /// A comment is no decision, so a log entry with no choice leaves its request on the pile, but only for a request that has options: the log cannot tell such an entry from the
    /// answer to a request with none (also an answer with no choice), and that one decides it. A request the teams do not list any more is settled already, and counts.
    public static func itemIDs(in recent: [DecisionEntry], among teams: [Team]) -> Set<String> {
        var ids = Set<String>()
        var withOptions: Set<String>?
        for entry in recent {
            guard case .queued = entry.state else { continue }
            let key = DeskItem.key(org: entry.org, team: entry.team, request: entry.target)
            if entry.isComment {
                let commentable = withOptions ?? requestsWithOptions(in: teams)
                withOptions = commentable
                if commentable.contains(key) { continue }
            }
            ids.insert(key)
        }
        return ids
    }

    private static func requestsWithOptions(in teams: [Team]) -> Set<String> {
        var keys = Set<String>()
        for team in teams {
            for request in team.view.requests where !request.options.isEmpty {
                keys.insert(DeskItem.key(org: team.view.org, team: team.view.team, request: request.id))
            }
        }
        return keys
    }
}
