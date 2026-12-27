import AgencyAPI
import Foundation

/// A team of a unit's page: the unit that a harness runs, which is a team of its org with the unit's id and name (`web/src/pages/org-chart/model/subtree.ts`).
public struct UnitTeam: Equatable, Sendable {
    public let org: String
    public let team: String
    /// The unit's name for the team.
    public let label: String

    public init(org: String, team: String, label: String) {
        self.org = org
        self.team = team
        self.label = label
    }

    /// `org/team`, the key a team is known by across orgs.
    public var key: String { "\(org)/\(team)" }
}

/// What is known of one team's view: it is still being read, it could not be read and nothing was read before, or it was read (a copy included).
public enum TeamRead: Equatable, Sendable {
    case loading
    case failed(TeamFailure)
    case ready(Team)
}

/// A participant of a team of the unit, with what the viewer needs to know of them at a glance.
public struct ParticipantRow: Equatable, Sendable, Identifiable {
    public let place: UnitTeam
    public let person: PersonStatus
    public let presence: Presence
    public var id: String { "\(place.key)/\(person.id)" }
}

/// A work item that cannot move, with the team it is in and why it is blocked and since when.
public struct BlockedRow: Equatable, Sendable, Identifiable {
    public let place: UnitTeam
    public let item: WorkItem
    public let blocked: Blocked
    public var id: String { "\(place.key)/\(item.rawRef)" }
}

/// How one team of the unit was read: it has not answered yet, it could not be read, or it answered, from its own node or as a copy.
public enum TeamLine: Equatable, Sendable {
    case loading(UnitTeam)
    case failed(UnitTeam, TeamFailure)
    case ready(UnitTeam, source: TeamSnapshot.Source)

    public var place: UnitTeam {
        switch self {
        case .loading(let place), .failed(let place, _), .ready(let place, _): place
        }
    }
}

/// What the 状態 tab says of the teams it could not read as they are, above the lanes (`web/src/pages/org-chart/ui/tabs/state/TeamNotices.tsx`): the teams that failed, named in one line with why,
/// and each team shown as a copy that could not be renewed, with how old it is and why. A team still being read has no notice (its place in the lanes is a bar), and a team read from
/// its own node, or a copy that was renewed, has nothing to say.
public struct TeamNotices: Equatable, Sendable {
    public struct Copy: Equatable, Sendable {
        public let place: UnitTeam
        public let notice: String
    }

    /// The names of the teams that could not be read, in the order of the unit.
    public let failed: [String]
    /// Why they could not be read, each reason once.
    public let causes: [String]
    public let copies: [Copy]

    /// `nil` when no team has anything to say.
    public static func of(_ lines: [TeamLine], now: Date) -> TeamNotices? {
        let failures = lines.compactMap { line -> (label: String, reason: String)? in
            guard case .failed(let place, let failure) = line else { return nil }
            return (place.label, failure.reason)
        }
        let copies = lines.compactMap { line -> Copy? in
            guard case .ready(let place, let source) = line, let notice = source.staleNotice(now: now) else { return nil }
            return Copy(place: place, notice: notice)
        }
        guard !failures.isEmpty || !copies.isEmpty else { return nil }
        let causes = failures.map(\.reason).reduce(into: [String]()) { seen, reason in if !seen.contains(reason) { seen.append(reason) } }
        return TeamNotices(failed: failures.map(\.label), causes: causes, copies: copies)
    }
}

/// The people and agents of a unit's teams (the unit's and those of the units under it) by what they are doing, how each team was read, and the work that cannot move,
/// from the team views the viewer reads (`web/src/pages/org-chart/ui/tabs/state/participants.ts`). A team that has not answered or that failed contributes nothing and is said as that: none of
/// it is counted as nobody. The viewer is not listed among the participants (the team addresses them by a name of its own).
public struct UnitParticipants: Equatable, Sendable {
    public struct Lane: Equatable, Sendable {
        public let presence: Presence
        public let rows: [ParticipantRow]
    }

    public let teams: [TeamLine]
    /// The lanes that have someone in them.
    public let lanes: [Lane]
    public let blocked: [BlockedRow]
    /// Every team of the unit has answered: a total of what is listed is then a total of the unit.
    public let isComplete: Bool

    /// A team is still being read: its place in the lanes is a bar, and nobody listed is never said as nobody.
    public var isReading: Bool {
        teams.contains { if case .loading = $0 { true } else { false } }
    }

    /// The lanes in the order they are drawn: the ones who wait on the viewer first.
    public static let laneOrder: [Presence] = [.needsYou, .working, .waiting, .idle, .away]

    /// How many blocked rows are shown before the rest fold away.
    public static let blockedShown = 8

    /// How many blocked rows are behind the fold.
    public static func hiddenBlocked(total: Int) -> Int { max(0, total - blockedShown) }

    /// - Parameters:
    ///   - teams: the unit's teams, as `UnitSubtree.teamsUnder` lists them.
    ///   - read: what is known of a team's view; `nil` for a team the viewer has no read of, which is none of theirs and has no line.
    public static func make(teams places: [UnitTeam], read: (UnitTeam) -> TeamRead?) -> UnitParticipants {
        let asked = places.compactMap { place in read(place).map { (place: place, read: $0) } }
        let parts = asked.map { part(of: $0.place, $0.read) }
        let rows = parts.flatMap(\.rows)
        return UnitParticipants(
            teams: parts.map(\.line),
            lanes: laneOrder.map { presence in Lane(presence: presence, rows: rows.filter { $0.presence == presence }) }.filter { !$0.rows.isEmpty },
            blocked: parts.flatMap(\.blocked),
            isComplete: asked.allSatisfy { if case .ready = $0.read { true } else { false } }
        )
    }

    private static func part(of place: UnitTeam, _ read: TeamRead) -> (line: TeamLine, rows: [ParticipantRow], blocked: [BlockedRow]) {
        switch read {
        case .loading: return (.loading(place), [], [])
        case .failed(let failure): return (.failed(place, failure), [], [])
        case .ready(let team):
            let others = team.view.people.filter { $0.id != team.viewer }
            let rows = others.map { ParticipantRow(place: place, person: $0, presence: Presence(of: $0, waitingOnViewer: team.waitingOnViewer)) }
            return (.ready(place, source: team.source), rows, blockedRows(of: team, in: place))
        }
    }

    /// Work that cannot move, other than what is already being worked on or finished.
    private static func blockedRows(of team: Team, in place: UnitTeam) -> [BlockedRow] {
        team.view.work.compactMap { item in
            guard let blocked = item.blocked, item.status != .inProgress, item.status != .done else { return nil }
            return BlockedRow(place: place, item: item, blocked: blocked)
        }
    }
}

extension TeamSnapshot.Source {
    /// What a team's tab says of a copy that could not be renewed: when it was read, or that it never was, and why. When the node gave a code this app knows, the cause is the code's
    /// own sentence and none of the node's text is drawn; with no code, or one this app does not know, it is the node's text (one line, cut short), and a code that is not known with
    /// no text is "the reason is not known". Nothing for the team's own view, for a copy that was renewed, and for a source a newer node names.
    public func staleNotice(now: Date) -> String? {
        guard case .replica(let fetchedAt, _, let error, let code) = self, error != nil || code != nil else { return nil }
        let known = code.flatMap { $0 == .unknown ? nil : $0 }
        let text = known == nil ? error : nil
        let said = known.map(Ja.ReasonCodes.words) ?? (text == nil ? Ja.ReasonCodes.words(.unknown) : nil)
        let when = fetchedAt.map { Ago.text(from: $0.date, now: now) }
        switch (when, text, said) {
        case (nil, let text?, _): return Ja.Desk.neverRead(reason: text)
        case (let when?, let text?, _): return Ja.Desk.staleCopy(when: when, reason: text)
        case (nil, nil, let said?): return Ja.Desk.neverReadFor(cause: said)
        case (let when?, nil, let said?): return Ja.Desk.staleCopyFor(when: when, cause: said)
        case (_, nil, nil): return nil
        }
    }
}

extension PersonStatus.State {
    /// The mark that tells what a participant is doing, as the tree marks an agent; none for a state this app does not know, which is never drawn as idle.
    public var mark: StateMarkName? {
        switch self {
        case .working: .working
        case .idle: .idle
        case .away: .away
        case .unknown: nil
        }
    }
}
