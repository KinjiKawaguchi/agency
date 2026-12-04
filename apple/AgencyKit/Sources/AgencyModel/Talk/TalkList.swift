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
    /// - Parameter offered: the list the teams are chosen from, when it is not `agents` itself: a search narrows the rows but not the teams to choose from.
    public static func filtered(_ agents: [TalkableAgent], by filter: TalkListFilter, offered: [TalkableAgent]? = nil) -> [TalkableAgent] {
        let words = fold(filter.query).split(whereSeparator: \.isWhitespace).map(String.init)
        let teams = Set(teamChoices(offered ?? agents).map(\.key)).intersection(filter.teams)
        return agents.filter { agent in
            if !teams.isEmpty, !teams.contains(teamKey(of: agent)) { return false }
            let haystack = fold("\(agent.label) \(agent.teamLabel)")
            return words.allSatisfy { haystack.contains($0) }
        }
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
        return counts.reduce(0, +)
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
    /// The replies not read, as the node counts them: said only when there are some.
    public let unread: Int?
    /// The line around the words searched for, when the search found one.
    public let hit: String?
    /// When the conversation last moved, or that nothing was written; for a search that found an entry, when that entry was written.
    public let last: String
    /// The ring of the face.
    public let presence: Presence?

    public init(of agent: TalkableAgent, now: Date) {
        name = agent.label
        team = Ja.Talk.team(agent.teamLabel)
        state = Ja.Talk.state(agent.state?.rawValue)
        isAwaitingReply = agent.isAwaitingReply
        presence = Presence(agentState: agent.state)
        unread = agent.unread.flatMap { $0 > 0 ? $0 : nil }
        hit = agent.hit?.text
        if let found = agent.hit {
            last = Ja.Talk.last(found.kind, when: Ago.text(from: found.at.date, now: now))
        } else {
            last = agent.last.map { Ja.Talk.last($0.kind, when: Ago.text(from: $0.at.date, now: now)) } ?? Ja.Talk.noConversation
        }
    }

    /// What a screen reader says of the row: all of it, so that the ring and the dimming of a face are not the only way to know a state.
    public var spoken: String {
        ([name, team] + [state].compactMap { $0 } + (isAwaitingReply ? [Ja.Talk.awaitingReply] : []) + [unread.map(Ja.Inbox.newReplies)].compactMap { $0 } + [hit].compactMap { $0 } + [last])
            .joined(separator: "、")
    }
}
