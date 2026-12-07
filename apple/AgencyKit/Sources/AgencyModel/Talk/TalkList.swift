import AgencyAPI
import Foundation

/// What narrows the list of agents: words in a name or in a team's name, and the teams chosen. Nothing chosen narrows nothing. The words typed stay in the app: they are
/// held by the screen only, and never counted, logged or kept.
public struct TalkListFilter: Equatable, Sendable {
    public var query: String
    /// The keys of the chosen teams (`TalkList.teamKey(of:)`).
    public var teams: Set<String>

    public static let none = TalkListFilter()

    public init(query: String = "", teams: Set<String> = []) {
        self.query = query
        self.teams = teams
    }

    /// The words typed, as the chip that takes them off says them; `nil` when none are typed.
    public var typedWords: String? {
        let words = query.trimmingCharacters(in: .whitespacesAndNewlines)
        return words.isEmpty ? nil : words
    }
}

/// The list of agents one can talk to, as the web's `agentFilter` works it out (the same cases are tested here): which agents a filter leaves, the teams one can choose and
/// what is counted.
public enum TalkList {
    /// A team to choose, and what it is called on the choice.
    public struct TeamChoice: Equatable, Sendable, Identifiable {
        public let key: String
        public let label: String
        public var id: String { key }
    }

    /// A team of an agent, apart from another org's team of the same name.
    public static func teamKey(of agent: TalkableAgent) -> String { "\(agent.org)/\(agent.team)" }

    /// The teams the agents are in, in the order they first appear; a label two teams share is told apart by its org.
    public static func teamChoices(_ agents: [TalkableAgent]) -> [TeamChoice] {
        var seen: Set<String> = []
        let firsts = agents.filter { seen.insert(teamKey(of: $0)).inserted }
        return firsts.map { agent in
            let isShared = firsts.contains { $0.id != agent.id && teamKey(of: $0) != teamKey(of: agent) && $0.teamLabel == agent.teamLabel }
            return TeamChoice(key: teamKey(of: agent), label: isShared ? "\(agent.teamLabel) (\(agent.org))" : agent.teamLabel)
        }
    }

    /// The agents the filter leaves, in their order: a name or a team's name holds every word typed (any case, width and spacing of the words), and the team is one of those
    /// chosen that the list still has. A chosen team that no agent of the list is in any more (its node could not be read this time) narrows nothing.
    public static func filtered(_ agents: [TalkableAgent], by filter: TalkListFilter, choicesFrom: [TalkableAgent]? = nil) -> [TalkableAgent] {
        let words = fold(filter.query).split(whereSeparator: \.isWhitespace).map(String.init)
        let teams = Set(teamChoices(choicesFrom ?? agents).map(\.key)).intersection(filter.teams)
        return agents.filter { agent in
            if !teams.isEmpty, !teams.contains(teamKey(of: agent)) { return false }
            let haystack = fold("\(agent.label) \(agent.teamLabel)")
            return words.allSatisfy { haystack.contains($0) }
        }
    }

    /// The agents the list shows: with the node's search (`named` is its rows, see `TalkSearch.rows(listed:)`) the words are the node's to match and only the chosen teams narrow
    /// them, the choices being the teams of the whole list; without it the names and teams are matched on this side.
    public static func shown(_ listed: [TalkableAgent], named: [TalkableAgent]?, by filter: TalkListFilter) -> [TalkableAgent] {
        guard let named else { return filtered(listed, by: filter) }
        return filtered(named, by: TalkListFilter(teams: filter.teams), choicesFrom: listed)
    }

    /// How many agents, and how many of them wait for a reply: numbers the node gave about the agents it listed.
    public static func counts(_ agents: [TalkableAgent]) -> (agents: Int, waiting: Int) {
        (agents.count, agents.filter(\.isAwaitingReply).count)
    }

    /// The replies not read in the whole list, as the node counts them: the sum over every agent listed, not over what a search or a chosen team leaves, and only when the node gave a
    /// number for every one of them (0 is a number) and every team was read. A partial sum is a floor that must not look like the total. `nil` otherwise; a head draws none for 0.
    public static func totalUnread(_ agents: [TalkableAgent], unavailable: [UnreadTeam]) -> Int? {
        guard unavailable.isEmpty, !agents.isEmpty else { return nil }
        let counts = agents.compactMap(\.unread)
        guard counts.count == agents.count else { return nil }
        return WireNumber.sum(counts)
    }

    private static func fold(_ text: String) -> String { text.precomposedStringWithCompatibilityMapping.lowercased() }
}

/// What a row of the list says of an agent, in words: the name, the team, what the team's runtime says it is doing, that a reply is awaited, and when the conversation last
/// moved. Every line is the node's or the glossary's; a state the node did not give is not said, and is never idle.
public struct TalkRowWords: Equatable, Sendable {
    public let name: String
    public let team: String
    public let state: String?
    public let isAwaitingReply: Bool
    /// When the conversation last moved, or that nothing was written.
    public let last: String
    /// The ring of the face.
    public let presence: Presence?
    /// How many replies the node counts as new; `nil` for none and for a node that gave no number, never a count of the app's.
    public let unread: Int?
    /// The words of the newest entry that holds what was searched for, as the node gave them.
    public let hit: String?

    public init(of agent: TalkableAgent, now: Date) {
        name = agent.label
        team = Ja.Talk.team(agent.teamLabel)
        state = Ja.Talk.state(agent.state?.rawValue)
        isAwaitingReply = agent.isAwaitingReply
        presence = Presence(agentState: agent.state)
        // The entry shown is the hit when the search found one, else the last.
        let entry = agent.hit.map { (kind: $0.kind, at: $0.at) } ?? agent.last.map { (kind: $0.kind, at: $0.at) }
        last = entry.map { Ja.Talk.last($0.kind, when: Ago.text(from: $0.at.date, now: now)) } ?? Ja.Talk.noConversation
        unread = agent.unread.flatMap { $0 > 0 ? $0 : nil }
        hit = agent.hit?.text
    }

    /// The count in a row: a number above this is drawn as its most and a plus; the name keeps the exact one.
    public static let mostShownUnread = 99

    /// What a screen reader says of the row: all of it, so that the ring and the dimming of a face are not the only way to know a state.
    public var spoken: String {
        var parts: [String] = [name, team]
        if let state { parts.append(state) }
        if let unread { parts.append(Ja.Inbox.newReplies(unread)) }
        if isAwaitingReply { parts.append(Ja.Talk.awaitingReply) }
        if let hit { parts.append(hit) }
        parts.append(last)
        return parts.joined(separator: "、")
    }
}
