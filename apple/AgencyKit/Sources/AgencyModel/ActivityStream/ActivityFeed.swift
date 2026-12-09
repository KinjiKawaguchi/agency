import AgencyAPI
import Foundation

/// A team as the stream reads it.
public struct StreamTeam: Hashable, Sendable {
    public let org: String
    public let team: String

    public init(org: String, team: String) {
        self.org = org
        self.team = team
    }

    /// `org/team`, the name the stream tells a team by.
    public var key: String { "\(org)/\(team)" }
}

/// An event with the team it came from.
public struct TaggedActivity: Equatable, Sendable, Identifiable {
    public let org: String
    public let team: String
    public let event: ActivityEvent

    public init(org: String, team: String, event: ActivityEvent) {
        self.org = org
        self.team = team
        self.event = event
    }

    public var id: String { "\(org)/\(team)/\(event.id)" }
}

/// What the stream knows of one team (`TeamFeed` of `web/src/activity/stream.ts`).
struct ActivityFeed {
    /// Which feed this is of the store's: a team the account drops and lists again has a new one, so that a read that began on the old one can tell its feed is gone.
    let id: Int
    /// The ids of the events kept, so that an event the node gives again (two events may share a time, and each read starts a second early) is kept once.
    var seen: Set<String> = []
    /// The time of the last event seen, or of the answer when it had none: the next read starts from it.
    var cursor: Date?
    /// Rounds of this team so far, to ask a team whose node does not report activity only now and then.
    var rounds = 0
    var lastRoundAt: Date?
    var isFirstRead = true
    var isReading = false
}
