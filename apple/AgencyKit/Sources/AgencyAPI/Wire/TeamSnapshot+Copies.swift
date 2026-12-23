import Foundation

extension TeamView {
    /// The same view with another label: the name the account's own list of teams gives it (`/api/me`, which is the unit's label in an org written in units), where the
    /// team's runtime may report its id.
    func labeled(_ label: String) -> TeamView {
        TeamView(org: org, team: team, label: label, generatedAt: generatedAt, people: people, requests: requests, work: work, epics: epics)
    }
}

extension TeamSnapshot {
    /// The same snapshot, its view named `label`.
    public func labeled(_ label: String) -> TeamSnapshot { copy(view: view.labeled(label), reader: reader) }

    /// The same snapshot, read by the account `account` (`Me.account.id`).
    public func read(by account: String) -> TeamSnapshot { copy(view: view, reader: account) }

    private func copy(view: TeamView, reader: String?) -> TeamSnapshot {
        TeamSnapshot(view: view, viewer: viewer, mine: mine, waitingOnViewer: waitingOnViewer, relayedFor: relayedFor, agentParties: agentParties, personParties: personParties, ruleRequests: ruleRequests, source: source, reader: reader)
    }
}
