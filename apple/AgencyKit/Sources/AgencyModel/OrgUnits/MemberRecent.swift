import AgencyAPI
import Foundation

extension ActivityStreamStore.Options {
    /// The reads of the page of a member: as far back as the page shows, and a round for each of the screen's polls.
    public static var recentActivity: Self {
        var options = Self()
        options.firstWindow = MemberRecent.window
        options.interval = TimeInterval(Ja.Loading.pollSeconds)
        return options
    }
}

/// What the recent activity on the page of a member is made of (`web/src/pages/org-chart/ui/person/recent.ts`, `heldRefs.ts`, and `RecentActivity` of `PersonPage.tsx`).
public enum MemberRecent {
    /// How many of a member's latest events show, and how far back they go.
    public static let shown = 8
    public static let window: TimeInterval = 6 * 3_600

    /// The events that are the member's: the messages they sent or were sent, what was added for them, and the pull requests they opened or merged, by the runtime's name for them in the team the
    /// event came from (`nameIn`, by `org/team`: a name is only theirs within the team that gives it). The names are the node's (`personParties`, `agentParties`), never worked out from a label.
    /// Newest first, within the window and at most `shown`; the moves of their tasks come with the refs of the tasks they hold (`refs`).
    public static func of(_ events: [TaggedActivity], nameIn: [String: String], refs: Set<String>, now: Date) -> [TaggedActivity] {
        let since = now.addingTimeInterval(-window)
        let theirs = events.enumerated().filter { $0.element.event.at.date >= since && isTheirs($0.element, nameIn: nameIn, refs: refs) }
        let newestFirst = theirs.sorted { ($0.element.event.at, $1.offset) > ($1.element.event.at, $0.offset) }
        return newestFirst.prefix(shown).map(\.element)
    }

    private static func isTheirs(_ tagged: TaggedActivity, nameIn: [String: String], refs: Set<String>) -> Bool {
        // The moves of the tasks they hold are theirs whichever team reports them.
        if case .statusChanged(let ref, _, _, _, _) = tagged.event.kind { return refs.contains(ref) }
        guard let name = nameIn["\(tagged.org)/\(tagged.team)"] else { return false }
        switch tagged.event.kind {
        case .message(let from, let to, _): return from == name || to == name
        case .itemAdded(_, _, let assignee, _): return assignee == name
        case .prOpened(_, _, let by, _, _), .prMerged(_, _, let by, _, _, _): return by == name
        case .statusChanged: return false
        }
    }

    /// The refs of every task and project a member holds, in any state (the backlog and the done ones too), by the name each team's runtime gives them (`names`, a team's key `org/team` to that name):
    /// the moves of those are theirs to show. A team that does not name them gives none.
    public static func heldRefs(_ answer: OrgTicketsAnswer, names: [String: String]) -> Set<String> {
        var refs = Set<String>()
        for team in answer.teams {
            guard let name = names["\(answer.org)/\(team.team)"] else { continue }
            for epic in team.epics {
                for ticket in [epic.ticket] + epic.children where ticket.assignee == name { refs.insert(ticket.rawRef) }
            }
            for ticket in team.withoutEpic where ticket.assignee == name { refs.insert(ticket.rawRef) }
        }
        return refs
    }

    /// The teams of the member's unit and of the units under it, then the ones of the org that name them (`org/team`) and are not among them: a person in a unit with no team of its own is read in
    /// the teams that give them a name.
    public static func teams(of page: MemberPage?, org: String, tree: UnitTree) -> [UnitTeam] {
        guard let page else { return [] }
        let member = page.member
        return teams(sittingIn: member.kind == .agent ? member.unit : member.team, org: org, tree: tree, naming: Array(page.names.keys))
    }

    static func teams(sittingIn unit: String?, org: String, tree: UnitTree, naming: [String]) -> [UnitTeam] {
        let own = unit.map { UnitSubtree.teamsUnder($0, org: org, in: tree) } ?? []
        let known = Set(own.map { "\($0.org)/\($0.team)" })
        let extra = naming.sorted().filter { !known.contains($0) }.map { key in
            let team = String(key.drop { $0 != "/" }.dropFirst())
            return UnitTeam(org: org, team: team, label: tree.units[team]?.label ?? key)
        }
        return own + extra
    }

    /// What the tickets say of the tasks a member holds, as far as the recent activity needs them: their refs, and whether they are still being asked (`useHeldRefs`). The tickets are the owner's alone;
    /// a viewer the node does not give them to has no refs and is not waited for.
    public struct Held: Equatable, Sendable {
        public let refs: Set<String>
        public let isReading: Bool

        public init(refs: Set<String>, isReading: Bool) {
            self.refs = refs
            self.isReading = isReading
        }

        public static func of(access: TabAccess, names: [String: String], answer: OrgTicketsAnswer?, hasFailed: Bool) -> Held {
            let isEnabled = access == .available && !names.isEmpty
            let refs = isEnabled ? answer.map { MemberRecent.heldRefs($0, names: names) } ?? [] : []
            return Held(refs: refs, isReading: access == .loading || (isEnabled && answer == nil && !hasFailed))
        }
    }

    /// One row of the list: when, the team's name where the page reads several, and the line.
    public struct Row: Equatable, Sendable, Identifiable {
        public let id: String
        public let at: Date
        public let team: String?
        public let line: Line
    }

    /// What the section says (`RecentActivity` of the web's `PersonPage.tsx`). The words stay while the events are read, and only the list is a bar.
    public enum Section: Equatable, Sendable {
        /// A member no team gives a state to, and that is not an agent: no section.
        case hidden
        /// None of the member's unit's teams, and none that names them, reports activity.
        case noTeam
        /// Nothing has been said yet, and a team (or the tickets) is still being read: an empty list is not "nothing happened".
        case awaited
        /// `isEmpty`: nothing moved, and every team was read and reports activity, so that nothing is known to have happened; with a team that could not be read, or that reports none, the list says nothing either way.
        case known(rows: [Row], unread: [String], isEmpty: Bool)
    }

    /// The streams of the teams, the way the web's page reads them.
    public struct Stream: Equatable, Sendable {
        public let events: [TaggedActivity]
        public let failing: [String]
        public let unreported: [String]
        public let pending: [String]

        public init(events: [TaggedActivity], failing: [String], unreported: [String], pending: [String]) {
            self.events = events
            self.failing = failing
            self.unreported = unreported
            self.pending = pending
        }
    }

    /// The section of the page that is open, from what the screen holds: the page (`nil` for a member the chart does not have), the stream, and the owner's tickets as last read.
    @MainActor
    public static func section(
        of page: MemberPage?, org: String, tree: UnitTree, activity: ActivityStreamStore?, access: TabAccess, answer: OrgTicketsAnswer?, hasFailed: Bool, now: Date
    ) -> Section {
        guard let page, let activity else { return .hidden }
        let read = teams(of: page, org: org, tree: tree)
        // Before the first round the store follows no team: every team of the page is still to be read, as on the web before its stream starts.
        let notAsked = read.map { "\($0.org)/\($0.team)" }.filter { !activity.followed.contains($0) }
        return section(
            of: page, teams: read,
            stream: Stream(events: activity.events, failing: activity.failing, unreported: activity.unreported, pending: activity.pending + notAsked),
            held: Held.of(access: access, names: page.names, answer: answer, hasFailed: hasFailed), now: now
        )
    }

    static func section(
        of page: MemberPage, teams: [UnitTeam], stream: Stream, held: Held, now: Date
    ) -> Section {
        let member = page.member
        guard member.kind == .agent || page.hasReading else { return .hidden }
        guard !teams.isEmpty else { return .noTeam }
        let recent = of(stream.events, nameIn: page.names, refs: held.refs, now: now)
        if recent.isEmpty && (!stream.pending.isEmpty || held.isReading) { return .awaited }
        let labels = Dictionary(teams.map { ("\($0.org)/\($0.team)", $0.label) }, uniquingKeysWith: { first, _ in first })
        let rows = recent.map { tagged in
            Row(id: tagged.id, at: tagged.event.at.date, team: labels.count > 1 ? labels["\(tagged.org)/\(tagged.team)"] ?? tagged.team : nil, line: line(of: tagged.event))
        }
        let unread = stream.failing.map { labels[$0] ?? $0 }
        return .known(rows: rows, unread: unread, isEmpty: rows.isEmpty && unread.isEmpty && stream.unreported.isEmpty)
    }

    /// The one line an event is told in: what happened, and the title of the thing it happened to; the sender and the receiver of a message.
    public struct Line: Equatable, Sendable {
        public let words: String
        public let text: String
        public let isSummary: Bool
    }

    public static func line(of event: ActivityEvent) -> Line {
        typealias W = Ja.UnitState.Flow
        switch event.kind {
        case .message(let from, let to, let summary):
            return Line(words: W.from(from, to), text: summary.isEmpty ? W.messageTo : summary, isSummary: !summary.isEmpty)
        case .statusChanged(let ref, let title, let from, let to, _):
            return Line(words: W.changed(ref, Ja.UnitTasks.state(from), Ja.UnitTasks.state(to)), text: title, isSummary: true)
        case .itemAdded(let ref, let title, let assignee, _):
            return Line(words: assignee.map { W.addedFor(ref, $0) } ?? W.added(ref), text: title, isSummary: true)
        case .prOpened(let ref, let title, _, _, _):
            return Line(words: W.opened(ref), text: title, isSummary: true)
        case .prMerged(let ref, let title, _, _, _, _):
            return Line(words: W.merged(ref), text: title, isSummary: true)
        }
    }
}
