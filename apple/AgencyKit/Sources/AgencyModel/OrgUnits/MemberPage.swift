import AgencyAPI
import Foundation

/// A request that holds a member up, in a team where they wait for the viewer's answer.
public struct AwaitedRequest: Equatable, Sendable {
    public let org: String
    public let team: String
    public let request: String
    /// The request's title, as the screen draws it.
    public let title: String

    public init(org: String, team: String, request: String, title: String) {
        self.org = org
        self.team = team
        self.request = request
        self.title = title
    }

    /// The desk's key of the request, which opens it in the inbox.
    public var deskKey: String { DeskItem.key(org: org, team: team, request: request) }
}

/// What the page of one member of an org says of them (`web/src/units/person/PersonPage.tsx`, `presence.ts`): the word beside their kind, the line their team's runtime gives, and the
/// requests of the viewer that hold them up. It is worked out from the teams' views and says nothing of a member no view names, never a state in its place.
public struct MemberPage: Equatable, Sendable {
    /// What the head says of them beside their kind: the viewer's turn, or waiting on someone else, when that is so; else the state their team gives.
    public enum Word: Equatable, Sendable {
        case needsYou, waiting, working, idle, away
    }

    public struct Head: Equatable, Sendable {
        public let word: Word
        /// When the state changed, as the team gave it. The time a state changed is not the time a member began to wait, so the viewer's turn and waiting have none.
        public let since: Date?

        public init(word: Word, since: Date?) {
            self.word = word
            self.since = since
        }
    }

    public let member: ChartMember
    public let head: Head?
    /// The line the team's runtime gives (for example "no next item"); empty when it gives none or says nothing.
    public let note: String
    /// The requests that hold them up where they wait for the viewer, the first of them first.
    public let awaited: [AwaitedRequest]
    /// The teams are still being read and none has said anything of them yet: the head's state is a bar, not an absence.
    public let isStateAwaited: Bool
    /// Whether a view said what they are doing: the web's `reading`.
    public let hasReading: Bool
    /// How each team that names them calls them (`org/team` to the name its runtime gives), which is what a ticket's assignee is.
    public let names: [String: String]

    public init(member: ChartMember, head: Head?, note: String, awaited: [AwaitedRequest], isStateAwaited: Bool, hasReading: Bool, names: [String: String] = [:]) {
        self.names = names
        self.member = member
        self.head = head
        self.note = note
        self.awaited = awaited
        self.isStateAwaited = isStateAwaited
        self.hasReading = hasReading
    }

    /// - Parameters:
    ///   - snapshots: the views of the teams of the org that have been read.
    ///   - isReadingStates: a team of the org is still being read for the first time.
    public static func of(_ member: ChartMember, in chart: OrgChartAnswer, snapshots: [TeamSnapshot], isReadingStates: Bool) -> MemberPage {
        let teams = snapshots.filter { $0.view.org == chart.org }
        let reading = Reading.of(member, in: chart, teams: teams)
        let memberships = Self.memberships(of: teams, names: reading?.teamNames ?? [:])
        let urgent = Self.urgent(memberships)
        let isAgent = member.kind == .agent
        return MemberPage(
            member: member,
            head: Self.head(urgent: urgent, reading: reading),
            note: reading?.note ?? "",
            awaited: memberships.flatMap(\.awaited),
            // A person in no team who is not the viewer has no state to wait for: the node gives none for them.
            isStateAwaited: reading == nil && isReadingStates && (isAgent || member.team != nil || chart.viewer == member.id),
            hasReading: reading != nil,
            names: reading?.teamNames ?? [:]
        )
    }

    /// What the teams say of one member: the state of the participant they are, with the name each team's runtime has for them (`org/team` to the participant's `id`).
    struct Reading: Equatable {
        let state: PersonStatus.State
        let since: Date?
        let note: String
        let teamNames: [String: String]

        /// An agent by the node's join of a participant to them (`agentParties`); a person by `personParties`, and the viewer, whom a team addresses by a name of its own
        /// (`TeamSnapshot.viewer`), where no entry of that team names the member. A state a team does not know never takes the place of an earlier reading of a person: a person is in several teams.
        static func of(_ member: ChartMember, in chart: OrgChartAnswer, teams: [TeamSnapshot]) -> Reading? {
            var found: Reading?
            for snapshot in teams {
                guard let participant = Self.participant(of: member, in: snapshot, viewer: chart.viewer) else { continue }
                let names = (found?.teamNames ?? [:]).merging([Self.key(snapshot): participant.id]) { _, new in new }
                if member.kind == .person, let before = found, participant.state == .unknown {
                    found = Reading(state: before.state, since: before.since, note: before.note, teamNames: names)
                } else {
                    found = Reading(state: participant.state, since: participant.since?.date, note: participant.status, teamNames: names)
                }
            }
            return found
        }

        static func key(_ snapshot: TeamSnapshot) -> String { "\(snapshot.view.org)/\(snapshot.view.team)" }

        private static func participant(of member: ChartMember, in snapshot: TeamSnapshot, viewer: String?) -> PersonStatus? {
            switch member.kind {
            case .agent:
                return snapshot.agentParties?.first { $0.id == member.id }.flatMap { party in snapshot.view.people.first { $0.id == party.name } }
            case .person:
                let parties = snapshot.personParties ?? []
                if let party = parties.first(where: { $0.id == member.id }) { return snapshot.view.people.first { $0.id == party.name } }
                guard let viewer, viewer == member.id, let name = snapshot.viewer else { return nil }
                return snapshot.view.people.first { $0.id == name }
            case .unknown:
                return nil
            }
        }
    }

    /// A member as one team lists them, and what they need from the viewer there.
    struct Membership: Equatable {
        let presence: Presence
        let awaited: [AwaitedRequest]
    }

    /// The participants the teams name as this member, in the teams that were read: a team that does not list the name has no participant for them.
    static func memberships(of teams: [TeamSnapshot], names: [String: String]) -> [Membership] {
        teams.compactMap { snapshot in
            guard let name = names[Reading.key(snapshot)], let person = snapshot.view.people.first(where: { $0.id == name }) else { return nil }
            let presence = Presence(of: person, waitingOnViewer: Set(snapshot.waitingOnViewer))
            let requests = presence == .needsYou ? snapshot.view.requests.filter { $0.blocks.contains(person.id) } : []
            return Membership(
                presence: presence,
                awaited: requests.map { AwaitedRequest(org: snapshot.view.org, team: snapshot.view.team, request: $0.id, title: $0.title) }
            )
        }
    }

    /// What a member needs of the viewer, if anything: the viewer's answer, in any team, before waiting on someone else.
    static func urgent(_ memberships: [Membership]) -> Word? {
        if memberships.contains(where: { $0.presence == .needsYou }) { return .needsYou }
        return memberships.contains { $0.presence == .waiting } ? .waiting : nil
    }

    static func head(urgent: Word?, reading: Reading?) -> Head? {
        if let urgent { return Head(word: urgent, since: nil) }
        guard let reading else { return nil }
        switch reading.state {
        case .working: return Head(word: .working, since: reading.since)
        case .idle: return Head(word: .idle, since: reading.since)
        case .away: return Head(word: .away, since: reading.since)
        case .unknown: return nil
        }
    }
}
