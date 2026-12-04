import AgencyAPI
import Foundation
import Observation

/// The node's search of the names, the teams and the messages of the conversations (`POST /api/conversations/search`).
public protocol ConversationSearchSource: Sendable {
    func searchConversations(words: String) async throws -> ConversationList
}

extension NodeClient: ConversationSearchSource {}

/// The words typed in the talk list's search, asked of the node after a pause, as the web does it (`useNodeSearch`). The words go in the body of the call and live only here, in memory:
/// they are never kept, logged or put in an address. Only the answer for the words as they stand is used: an older answer that arrives late is another read.
@MainActor
@Observable
public final class TalkSearchStore {
    public enum Status: Equatable, Sendable {
        /// Nothing is searched for: the list is the list as it was read.
        case off
        /// The words typed are waiting for their pause, or the node has not answered yet.
        case searching
        /// The node has no such route (404): it is a node that does not list the search, and the names and teams are filtered on this side.
        case unsupported
        case found([TalkableAgent])
        /// The call failed; the words say why, and the rows are the list from before.
        case failed(String)
    }

    /// The pause after the last key before the node is asked: one call for what was typed, not one for each letter.
    public static let pause: Duration = .milliseconds(300)
    /// The most the node takes of the words searched for (`docs/protocol.md`): the field takes no more.
    public static let mostCharacters = 100

    public private(set) var status: Status = .off
    /// Whether the node lists `conversationSearch`. Set with the list.
    public var isOffered = false

    @ObservationIgnored private let source: (any ConversationSearchSource)?
    @ObservationIgnored private let pause: Duration
    /// What the rows were before a search that has not answered (or failed): they stay and are not emptied for it.
    @ObservationIgnored private var rowsBefore: [TalkableAgent]?
    @ObservationIgnored private var current = ""

    public init(source: (any ConversationSearchSource)?, pause: Duration = TalkSearchStore.pause) {
        self.source = source
        self.pause = pause
    }

    /// The words of a search as they are sent: trimmed, and none when there is nothing but white space.
    public static func words(of typed: String) -> String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// Whether the search is the node's: it is offered and has not answered 404. Otherwise the names and the teams are filtered on this side.
    public var isNodeSearch: Bool { isOffered && source != nil && status != .unsupported }

    /// What the search says under the head: that it is searching, or why it could not (and that the rows below are from before). `nil` while it says nothing.
    public func line(for typed: String) -> Status? {
        guard isNodeSearch, !Self.words(of: typed).isEmpty else { return nil }
        switch status {
        case .searching, .failed: return status
        case .off, .unsupported, .found: return nil
        }
    }

    /// The agents to show: with the node's search the words are the node's to match, and the chosen teams narrow its answer; a node that does not search keeps the names-and-teams
    /// filter on this side. While a search has not answered or has failed, the rows from before stay.
    public func shown(of agents: [TalkableAgent], by filter: TalkListFilter) -> [TalkableAgent] {
        let named: [TalkableAgent]?
        switch status {
        case .found(let found): named = found
        case .off: named = isNodeSearch ? agents : nil
        case .searching, .failed: named = isNodeSearch ? (rowsBefore ?? agents) : nil
        case .unsupported: named = nil
        }
        guard let named else { return TalkList.filtered(agents, by: filter) }
        return TalkList.filtered(named, by: TalkListFilter(query: "", teams: filter.teams), offered: agents)
    }

    /// Whether to say that nothing matches: not while a search is under way, and not for one that failed (its rows are the ones from before).
    public var mayCallNoMatch: Bool {
        switch status {
        case .searching, .failed: false
        case .off, .unsupported, .found: true
        }
    }

    /// The words as they stand: asks the node once after the pause, and says that it is searching from the first letter. Called again for each change; a call that is overtaken by a
    /// newer one (or cancelled) changes nothing.
    public func typed(_ typed: String) async {
        let words = Self.words(of: typed)
        current = words
        guard isNodeSearch, !words.isEmpty, words.unicodeScalars.count <= Self.mostCharacters else {
            if status != .off { status = .off }
            rowsBefore = nil
            return
        }
        status = .searching
        do {
            try await Task.sleep(for: pause)
            try await ask(words)
        } catch is CancellationError {
            return
        } catch {
            return
        }
    }

    /// Asks again for the words that failed.
    public func retry() async {
        guard !current.isEmpty, case .failed = status else { return }
        status = .searching
        try? await ask(current)
    }

    private func ask(_ words: String) async throws {
        guard let source else { return }
        do {
            let found = try await source.searchConversations(words: words)
            guard current == words, !Task.isCancelled else { return }
            rowsBefore = found.agents
            status = .found(found.agents)
        } catch is CancellationError {
            throw CancellationError()
        } catch NodeError.http(404, _) {
            guard current == words else { return }
            status = .unsupported
        } catch {
            guard current == words, !Task.isCancelled else { return }
            status = .failed(DeskStore.reason(error))
        }
    }
}
