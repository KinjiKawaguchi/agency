import AgencyAPI
import Foundation

/// What the decision log says is still on its way: the requests answered by an entry that the node holds as `queued`, which must not come back to the pile before the team has applied them.
public enum QueuedDecisions {
    public static func itemIDs(in recent: [DecisionEntry], among teams: [Team]) -> Set<String> {
        Set(teams.flatMap { team in
            team.view.requests
                .filter { request in recent.contains { decides($0, request, of: team.view) } }
                .map { DeskItem.key(org: team.view.org, team: team.view.team, request: $0.id) }
        })
    }

    /// An entry answers the request whose `answerWith` has its kind and target: the target of a judgement is a work item, not the request's id.
    /// A comment is no decision, so an `answer` with no choice leaves a request that has options on the pile, as the node has it: the same entry on a
    /// request with none decides it, and a `judge` in words is a judgement.
    private static func decides(_ entry: DecisionEntry, _ request: Request, of view: TeamView) -> Bool {
        guard case .queued = entry.state, entry.org == view.org, entry.team == view.team,
              request.answerWith == AnswerWith(kind: entry.kind, target: entry.target) else { return false }
        return !(entry.kind == .answer && entry.isComment && !request.options.isEmpty)
    }
}
