import AgencyAPI
import Foundation

/// A team as the screens use it: what the team reported, and who the viewer is in it.
public struct Team: Equatable, Sendable {
    public let view: TeamView
    /// The team runtime's name for the person the viewer answers for; `nil` when the team does not address the viewer.
    public let viewer: String?
    public let source: TeamSnapshot.Source
    /// The account that read it (`Me.account.id`): a message of a thread is the reader's own exactly when its `by` is this. `nil` for a team that was not read by an account.
    public let reader: String?
    /// The ids of the requests that are the viewer's to decide: the node's rule, never worked out here.
    public let mine: Set<String>
    /// The ids of the team's people who wait on the viewer: the node's rule, never worked out here.
    public let waitingOnViewer: Set<String>
    /// For the viewer's requests addressed to a seat or an external party they answer for: whom each is for, by request id.
    public let relayedFor: [String: String]
    /// The ids of the requests the node filed itself for a broken rule: the node's own record, never worked out from the author.
    public let ruleRequests: Set<String>

    public init(snapshot: TeamSnapshot) {
        view = snapshot.view
        viewer = snapshot.viewer
        source = snapshot.source
        reader = snapshot.reader
        mine = Set(snapshot.mine)
        waitingOnViewer = Set(snapshot.waitingOnViewer)
        relayedFor = snapshot.relayedFor ?? [:]
        ruleRequests = Set(snapshot.ruleRequests ?? [])
    }

    public var isReplica: Bool {
        if case .replica = source { true } else { false }
    }

    /// The copy could not be renewed: the team's node is out of reach, so nothing more can be asked of it.
    public var isUnreachable: Bool {
        if case .replica(_, _, let error, let code) = source { error != nil || code != nil } else { false }
    }

    /// `org/team`, unique across the orgs the node can reach.
    public var key: String { "\(view.org)/\(view.team)" }

    /// The person a team runtime calls `name`, if the team lists them.
    public func person(named name: String) -> PersonStatus? {
        view.people.first { $0.id == name }
    }
}
