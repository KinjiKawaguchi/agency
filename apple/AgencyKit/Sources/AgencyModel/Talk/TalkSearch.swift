import AgencyAPI
import Foundation
import Observation

/// What the node's search of the conversations needs: `NodeClient` is the real one.
public protocol TalkSearching: Sendable {
    func searchConversations(_ words: String) async throws -> ConversationList
}

extension NodeClient: TalkSearching {}

/// The search of the talk list, asked of the node as the person types (#1805, as the web's `useNodeSearch`): the words go to the node after a short pause, in the body of the call,
/// and are held here only while the screen is open: never counted, logged or kept. Only the answer for the words as they stand is used; an older one that arrives late is let go.
@MainActor
@Observable
public final class TalkSearch {
    /// The pause after the last key before the node is asked: one call for what was typed, not one for each letter.
    public static let pause: Duration = .milliseconds(300)

    /// The most the node takes of the words searched for (docs/protocol.md): the field takes no more.
    public static let mostCharacters = 100

    public enum State: Equatable, Sendable {
        /// Nothing is searched for: the list is the list as it was read.
        case off
        /// The words wait for their pause, or the node has not answered yet.
        case searching
        /// The node has no such route (404): the names and the teams are matched on this side.
        case unsupported
        case found(ConversationList)
        /// The node did not answer, or refused: why, in words.
        case failed(String)
    }

    public private(set) var state: State = .off
    /// Whether the node is asked at all: it lists the capability and has not answered 404 for the words.
    public private(set) var isOffered = false
    /// The rows of the last list shown, which stay while a search has not answered or failed, so that they are not emptied for it.
    @ObservationIgnored private var lastRows: [TalkableAgent]?
    @ObservationIgnored private var words = ""
    @ObservationIgnored private var task: Task<Void, Never>?
    @ObservationIgnored private let source: any TalkSearching
    @ObservationIgnored private let pause: @Sendable () async -> Void

    public init(source: any TalkSearching, pause: @escaping @Sendable () async -> Void = { try? await Task.sleep(for: TalkSearch.pause) }) {
        self.source = source
        self.pause = pause
    }

    /// Whether the node has not answered yet, or failed: the rows then are the ones shown before, and an empty list is not "no match".
    public var isPending: Bool {
        switch state {
        case .searching, .failed: true
        case .off, .unsupported, .found: false
        }
    }

    /// The words of a search as they are sent: trimmed, and none when there is nothing but white space.
    public static func words(of typed: String) -> String { typed.trimmingCharacters(in: .whitespacesAndNewlines) }

    /// The words typed so far, and whether the node offers a search. Called again with the same words it changes nothing.
    public func update(typed: String, isOffered: Bool) {
        let next = Self.words(of: typed)
        let isAsked = isOffered && !next.isEmpty && next.count <= Self.mostCharacters
        self.isOffered = isOffered
        guard isAsked else { return stop() }
        guard next != words else { return }
        ask(next)
    }

    /// Asks again for the words that are typed, after a failure.
    public func retry() {
        guard case .failed = state, !words.isEmpty else { return }
        ask(words)
    }

    private func stop() {
        task?.cancel()
        task = nil
        words = ""
        state = .off
    }

    private func ask(_ next: String) {
        task?.cancel()
        words = next
        state = .searching
        let (source, pause) = (source, pause)
        task = Task { [weak self] in
            await pause()
            guard !Task.isCancelled else { return }
            do {
                let answer = try await source.searchConversations(next)
                self?.arrive(.found(answer), for: next)
            } catch is CancellationError {
                return
            } catch NodeError.http(404, _) {
                self?.arrive(.unsupported, for: next)
            } catch {
                guard !DeskStore.isCancelled(error) else { return }
                self?.arrive(.failed(DeskStore.reason(error)), for: next)
            }
        }
    }

    /// Waits for the search under way, for a test.
    func settle() async { await task?.value }

    private func arrive(_ next: State, for asked: String) {
        guard asked == words else { return }
        state = next
    }

    /// The agents the list shows for the words typed: the node's matches, the list as it was read while nothing is searched for, and the rows that were shown before while the node has
    /// not answered or failed. `nil` when the names and teams are matched on this side (no search is offered, or the node has none).
    public func rows(listed: [TalkableAgent]) -> [TalkableAgent]? {
        guard isOffered, state != .unsupported else { return nil }
        let shown: [TalkableAgent]
        switch state {
        case .found(let answer): shown = answer.agents
        case .off, .unsupported: shown = listed
        case .searching, .failed: return lastRows ?? listed
        }
        lastRows = shown
        return shown
    }

    /// The count the node gave after a read mark moved, put in the row of that agent in the results kept, so that a row of a search does not say it again.
    func apply(unread: Int, org: String, team: String, talkWith: String) {
        if case .found(let answer) = state { state = .found(answer.with(unread: unread, org: org, team: team, talkWith: talkWith)) }
        lastRows = lastRows?.map { $0.org == org && $0.team == team && $0.talkWith == talkWith ? $0.with(unread: unread) : $0 }
    }
}
