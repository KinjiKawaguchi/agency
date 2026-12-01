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
    public func labeled(_ label: String) -> TeamSnapshot {
        TeamSnapshot(view: view.labeled(label), viewer: viewer, mine: mine, waitingOnViewer: waitingOnViewer, relayedFor: relayedFor, source: source)
    }
}
