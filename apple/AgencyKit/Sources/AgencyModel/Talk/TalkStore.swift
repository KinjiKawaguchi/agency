import AgencyAPI
import AgencyProtocol
import Foundation
import Observation

/// Where the Talk screen reads from: the home node's Client API. `NodeClient` is the real one.
public protocol TalkSource: Sendable {
    func me() async throws -> Me
    /// What the node says of itself, for the capability `agentMessages`.
    func about() async throws -> About
    func conversations() async throws -> ConversationList
    /// Moves the account's read mark of a conversation (capability `conversationUnread`) and answers the node's count of what is left unread.
    func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> ReadMarked
}

extension NodeClient: TalkSource {}

/// The agents the owner may talk to, newest conversation first, and the teams the node could not read (#808, part 4).
///
/// Only the team's owner reads it: the node lists the capability `agentMessages` when it serves conversations, a node that does not is not asked, a member the
/// node hosts is never asked, and for the others the node's answer is the test (403, or 404 for what is not theirs). The screen is offered (`isAvailable`) only
/// once a read worked; a read that failed (a node that is down) does not take it away. A list with no agent says "no agent takes messages" only when no team was unread.
@MainActor
@Observable
public final class TalkStore {
    /// What the node said of the conversations: `loading` until the first read has answered, then the list, or `nil` when the node answered that there is none to read for this viewer
    /// (a guest, a node without the capability, a refusal). A refresh under way, a failed one or a cancelled one does not take the list back (a failed one is the same list with `refreshFailed`).
    public private(set) var read: Reading<ConversationList?, String> = .loading
    /// Whether a read is under way now.
    public private(set) var isReading = false
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    /// What was last read; `nil` when it was never read, or the node has none to give this viewer.
    public var list: ConversationList? { read.whole.flatMap { $0 } }
    /// When `list` was read.
    public private(set) var readAt: Date?
    /// Whether the node let the owner read the list at least once. Not while it loads, not on a refusal, not when the node does not list the capability, not for
    /// a guest, and not when the read failed before it ever worked. A failed read later does not take it back.
    public private(set) var isAvailable = false
    /// Whether a read has finished at least once.
    public var hasRead: Bool {
        if case .complete = read { return true }
        return false
    }
    /// Why the last read failed, in words: it never worked, or it did and a refresh failed. `nil` when the last read worked.
    public var failureReason: String? {
        switch read {
        case .unreadable(let failures): failures.first?.why
        case .complete(_, let refreshFailed): refreshFailed
        case .loading, .partial: nil
        }
    }

    /// Whether the node searches the conversations (`conversationSearch`) and keeps read marks (`conversationUnread`), as of the last read of what it says of itself. With the
    /// capability missing the search field says names and teams, and no mark is sent: never an empty result standing for "not supported".
    public private(set) var offersSearch = false
    public private(set) var marksRead = false
    /// The search of the list, asked of the node as the person types.
    public let search: TalkSearch

    @ObservationIgnored private let source: any TalkSource
    @ObservationIgnored private let retry: RetryPolicy
    @ObservationIgnored private let now: @Sendable () -> Date
    /// The newest entry whose read mark was sent for each conversation, so that one is sent once for each; and whether the node refused the marks (403): none is sent after.
    @ObservationIgnored private var markedThrough: [String: String] = [:]
    @ObservationIgnored private var isMarkRefused = false

    /// - Parameters:
    ///   - search: where the node's search is asked; none leaves the search off.
    ///   - searchPause: waits between the last key and the call to the node; the usual short pause when none is given.
    public init(
        source: any TalkSource, search: (any TalkSearching)? = nil, searchPause: (@Sendable () async -> Void)? = nil, retry: RetryPolicy = .standard,
        now: @escaping @Sendable () -> Date = { Date() }
    ) {
        self.source = source
        self.search = searchPause.map { TalkSearch(source: search ?? NoSearch(), pause: $0) } ?? TalkSearch(source: search ?? NoSearch())
        self.retry = retry
        self.now = now
    }

    /// The agents, newest conversation first. Empty before a read.
    public var agents: [TalkableAgent] { list?.agents ?? [] }

    /// The teams whose agents the node could not read, so that an agent that is missing is not taken for one that does not exist.
    public var unavailable: [UnreadTeam] { list?.unavailable ?? [] }

    /// Whether to say "no agent takes messages": a list was read, it has nobody, and no team was left unread.
    public var saysNobodyTakesMessages: Bool { list.map { $0.agents.isEmpty && $0.unavailable.isEmpty } ?? false }

    /// The conversation's agent for an org's agent (`orgAgent`), for the button on its card in the org chart; `nil` when the node names none.
    public func agent(orgAgent id: String, in org: String) -> TalkableAgent? {
        agents.first { $0.org == org && $0.orgAgent == id }
    }

    public func refresh() async {
        isReading = true
        defer { isReading = false }
        do {
            let (source, retry) = (source, retry)
            let me = try await source.me()
            needsSignIn = false
            // A member the node hosts is never the owner: nothing is asked of the node for them, what it says of itself included.
            guard me.guest == nil else { return unavailableAnswer() }
            let about = try await retry.run { try await source.about() }
            guard about.capabilities.contains("agentMessages") else { return unavailableAnswer() }
            offersSearch = about.has(.conversationSearch)
            marksRead = about.has(.conversationUnread)
            let conversations = try await retry.run { try await source.conversations() }
            read = .complete(conversations)
            readAt = now()
            isAvailable = true
        } catch NodeError.http(403, _), NodeError.http(404, _) {
            // The node's answer to anyone who is not the owner: nothing to show, and nothing to say.
            unavailableAnswer()
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            read = failed(Ja.Desk.signInEnded)
        } catch is CancellationError {
            // A read that was cancelled says nothing: what was there stays.
        } catch {
            read = failed(DeskStore.reason(error))
        }
    }

    /// The list after a read that failed: what was read stays, with the reason, and a read that never worked is unreadable.
    private func failed(_ reason: String) -> Reading<ConversationList?, String> {
        read.whole.map { .complete($0, refreshFailed: reason) } ?? .unreadable(failures: [ReadFailure(why: reason)])
    }

    private func unavailableAnswer() {
        read = .complete(nil)
        readAt = nil
        isAvailable = false
        offersSearch = false
        marksRead = false
    }

    /// Moves the account's read mark of a conversation to its newest entry, once that entry has been on the screen, and puts the count the node answers in the list and in the results
    /// of a search (#1805): never a count of the app's. It sends once for each newest entry. A refusal (403) stops it for good, and no count is drawn that the node did not give; an
    /// entry the node does not hold (404) is let go; any other failure is silent, and the mark is tried again for the next newest entry or when the conversation is opened again.
    public func markRead(org: String, team: String, talkWith: String, through entry: String) async {
        let key = "\(org)/\(team)/\(talkWith)"
        guard marksRead, !isMarkRefused, markedThrough[key] != entry else { return }
        markedThrough[key] = entry
        do {
            let marked = try await source.markConversationRead(org: org, team: team, talkWith: talkWith, through: entry)
            if let list { read = .complete(list.with(unread: marked.unread, org: org, team: team, talkWith: talkWith), refreshFailed: failureReason) }
            search.apply(unread: marked.unread, org: org, team: team, talkWith: talkWith)
        } catch NodeError.http(403, _) {
            isMarkRefused = true
        } catch NodeError.http(404, _) {
            // An entry the node does not hold: it stays let go.
        } catch {
            markedThrough[key] = nil
        }
    }
}

/// The search of a store made with none: nothing is offered, so nothing is asked.
private struct NoSearch: TalkSearching {
    func searchConversations(_ words: String) async throws -> ConversationList { throw NodeError.http(status: 404, message: nil) }
}
