import Foundation

/// What a team's view says of one org agent: the state, since when, and the line the team's runtime gives (for example "no next item"; empty when it gives none).
public struct AgentReading: Equatable, Sendable {
    /// `nil` for a state this app does not know, which is never drawn as idle.
    public let state: UnitMember.State?
    public let since: Date?
    public let note: String

    public init(state: UnitMember.State?, since: Date? = nil, note: String = "") {
        self.state = state
        self.since = since
        self.note = note
    }
}
