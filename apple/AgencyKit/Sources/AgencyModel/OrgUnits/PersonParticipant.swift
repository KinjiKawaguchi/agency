import AgencyAPI
import Foundation

/// Which participant of a team's view is a person of the org: the one rule the tree of units and the page of a member read a person's state by
/// (`readPersons` of `web/src/entities/presence/model/usePersonStates.ts`).
enum PersonParticipant {
    /// The participant the node names as `person` (`personParties`) and, for the viewer, whom a team addresses by a name of its own (`TeamSnapshot.viewer`): that participant, where no entry
    /// of the team names the viewer, and none names that participant as another person. A name or a label is never matched: a participant called `bob` is not the person `bob`.
    /// - Parameter viewer: the org person who is the viewer (`OrgChartAnswer.viewer`); `nil` where the chart does not say.
    static func of(_ person: String, in snapshot: TeamSnapshot, viewer: String?) -> PersonStatus? {
        let parties = snapshot.personParties ?? []
        if let party = parties.first(where: { $0.id == person }) { return participant(named: party.name, in: snapshot) }
        guard let viewer, viewer == person, let name = snapshot.viewer, !parties.contains(where: { $0.name == name }) else { return nil }
        return participant(named: name, in: snapshot)
    }

    /// The persons of the org a team's view may say something of: the ones the node names, and the viewer.
    static func candidates(in snapshot: TeamSnapshot, viewer: String?) -> [String] {
        Array(Set((snapshot.personParties ?? []).map(\.id) + (viewer.map { [$0] } ?? [])))
    }

    private static func participant(named name: String, in snapshot: TeamSnapshot) -> PersonStatus? {
        snapshot.view.people.first { $0.id == name }
    }
}
