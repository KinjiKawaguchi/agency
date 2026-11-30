import Foundation

/// One team of an org, as a screen is asked to show only it: the desk opened from the chart of a team shows that team's requests.
public struct TeamScope: Equatable, Hashable, Sendable {
    public let org: String
    public let team: String

    public init(org: String, team: String) {
        self.org = org
        self.team = team
    }

    /// `<org>/<team>`, the key the desk keeps each team's answer under.
    var key: String { "\(org)/\(team)" }
}
