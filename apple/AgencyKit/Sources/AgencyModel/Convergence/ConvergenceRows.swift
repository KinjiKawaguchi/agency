import AgencyAPI
import Foundation

/// What the region says, as the web's words say it: every sentence is made here, and the node's own text is drawn only for a reason code this app does not know.
public struct ConvergenceLines: Equatable, Sendable {
    public let newest: String
    public let nodes: [ConvergenceNodeLines]
}

/// A node: `version` and `tookAt` for one that answered, `late` when the node says it is late, `body` for one that did not answer, and its teams.
public struct ConvergenceNodeLines: Equatable, Sendable, Identifiable {
    public let origin: String
    public let label: String
    public let isHome: Bool
    public let isLate: Bool
    public let version: String?
    public let tookAt: String?
    public let late: String?
    public let body: String?
    public let teams: [ConvergenceTeamLine]

    public var id: String { origin }
}

public struct ConvergenceTeamLine: Equatable, Sendable, Identifiable {
    public let team: String
    public let state: String

    public var id: String { team }
}

public enum ConvergenceRows {
    public static func lines(of answer: OrgConvergence, now: Date) -> ConvergenceLines {
        let newest = answer.newest.version
        let held = answer.newest.since.map { Ago.text(from: $0.date, now: now) }
        return ConvergenceLines(
            newest: held.map { Ja.Convergence.newestSince(JaFormat.integer(newest), $0) } ?? Ja.Convergence.newest(JaFormat.integer(newest)),
            nodes: answer.nodes.map { node($0, newest: newest, now: now) }
        )
    }

    private static func node(_ node: ConvergenceNode, newest: Int, now: Date) -> ConvergenceNodeLines {
        func lines(
            isLate: Bool = false, version: String? = nil, tookAt: String? = nil, body: String? = nil, teams: [ConvergenceTeamLine] = []
        ) -> ConvergenceNodeLines {
            ConvergenceNodeLines(
                origin: node.origin, label: node.label, isHome: node.isHome, isLate: isLate, version: version, tookAt: tookAt,
                late: isLate ? Ja.Convergence.late : nil, body: body, teams: teams
            )
        }
        switch node.state {
        case .read(let version, let tookAt, let isLate, let teams):
            return lines(
                isLate: isLate,
                version: version == newest ? Ja.Convergence.upToDate(JaFormat.integer(version)) : Ja.Convergence.behind(JaFormat.integer(version), JaFormat.integer(newest)),
                tookAt: tookAt.map { Ja.Convergence.tookAt(Ago.text(from: $0.date, now: now)) }, teams: teams.compactMap(team)
            )
        case .unreachable(let reason, let code):
            // A code this app knows is said in its own words; for one it does not (a newer node's), the sentence the node wrote, already one printable line.
            return lines(body: code == .unknown ? reason : Ja.Convergence.reason(code))
        case .notOffered(let release):
            return lines(body: Ja.Convergence.notOffered(release))
        }
    }

    /// A team's state in words; one a newer node writes is not drawn.
    private static func team(_ team: TeamConvergence) -> ConvergenceTeamLine? {
        switch team.state {
        case .running(let applied): ConvergenceTeamLine(team: team.team, state: applied.map { Ja.Convergence.Team.applied(JaFormat.integer($0)) } ?? Ja.Convergence.Team.notSaid)
        case .notStarted: ConvergenceTeamLine(team: team.team, state: Ja.Convergence.Team.notStarted)
        case .notConfigured: ConvergenceTeamLine(team: team.team, state: Ja.Convergence.Team.notConfigured)
        case .unknown: nil
        }
    }
}
