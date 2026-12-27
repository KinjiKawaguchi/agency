import AgencyAPI
import Foundation

/// What the owner's own page says in place of a state (`web/src/pages/org-chart/ui/person/waiting.ts`): how many requests wait for their answer in the teams of this org, and in which, as the node
/// lists them (`mine`). A team that could not be read is named, and what was read is said by team, never as a total that claims to be the whole; nothing is said as none for what is
/// not known.
public enum WaitingOnYou: Equatable, Sendable {
    /// A team of the org has not answered yet.
    case loading
    /// The teams that were read with the requests each holds for the viewer (only those that hold any), and the teams that could not be.
    case known(perTeam: [TeamCount], unread: [String])

    public struct TeamCount: Equatable, Sendable {
        public let team: String
        public let count: Int

        public init(team: String, count: Int) {
            self.team = team
            self.count = count
        }
    }

    public static func of(_ reads: [TeamReadState]) -> WaitingOnYou {
        if reads.contains(where: { $0.read == .loading }) { return .loading }
        var perTeam: [TeamCount] = []
        var unread: [String] = []
        for state in reads {
            switch state.read {
            case .ready(let snapshot):
                let count = snapshot.view.requests.filter { snapshot.mine.contains($0.id) }.count
                if count > 0 { perTeam.append(TeamCount(team: snapshot.view.label, count: count)) }
            case .failed: unread.append(state.team.label)
            case .loading: break
            }
        }
        return .known(perTeam: perTeam, unread: unread)
    }

    /// The total across the teams that were read.
    public var total: Int {
        if case .known(let perTeam, _) = self { WireNumber.sum(perTeam.map(\.count)) } else { 0 }
    }
}

/// What a member's page says of what they are doing now: for the viewer's own page, what waits for their answer; and, for a member no view gave a state for, why there is none.
public struct MemberNow: Equatable, Sendable {
    /// Why a member has no state: their team could not be read, or it does not say (an agent no participant names; a person the node does not name).
    public enum Unknown: Equatable, Sendable {
        case teamFailed, unreadable, human
    }

    public let isViewer: Bool
    /// What waits for the viewer's answer; only on the viewer's own page.
    public let waiting: WaitingOnYou?
    /// Set once the teams have been read and no view gave the member a state.
    public let unknown: Unknown?

    public init(isViewer: Bool, waiting: WaitingOnYou?, unknown: Unknown?) {
        self.isViewer = isViewer
        self.waiting = waiting
        self.unknown = unknown
    }

    public static func of(_ page: MemberPage, in chart: OrgChartAnswer, reads: [TeamReadState]) -> MemberNow {
        let member = page.member
        let isViewer = chart.viewer == member.id
        let isTeamFailed = member.team.map { team in reads.contains { $0.team.id == team && $0.read == .failed } } ?? false
        let unknown: Unknown? = page.hasReading || page.isStateAwaited ? nil : (isTeamFailed ? .teamFailed : (member.kind == .agent ? .unreadable : .human))
        return MemberNow(isViewer: isViewer, waiting: isViewer ? WaitingOnYou.of(reads) : nil, unknown: unknown)
    }
}
