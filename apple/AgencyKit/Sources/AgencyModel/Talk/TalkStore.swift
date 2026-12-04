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
    public enum Loading: Equatable, Sendable {
        case idle
        case loading
        case loaded
        case failed(String)
    }

    public private(set) var loading: Loading = .idle
    /// The Access session ended: the sign-in has to run again before anything else works.
    public private(set) var needsSignIn = false
    /// What was last read; `nil` when it was never read.
    public private(set) var list: ConversationList?
    /// When `list` was read.
    public private(set) var readAt: Date?
    /// Whether the node let the owner read the list at least once. Not while it loads, not on a refusal, not when the node does not list the capability, not for
    /// a guest, and not when the read failed before it ever worked. A failed read later does not take it back.
    public private(set) var isAvailable = false
    /// Whether a read has finished at least once. Set once and never reset: a refresh under way or a failed one does not make the screen unread again.
    public private(set) var hasAnswered = false
    /// Whether the node lists the capability `conversationUnread`: it counts the replies not read and keeps a read mark for each conversation. Read with the list.
    public private(set) var canCountUnread = false
    /// The node's search of names, teams and messages: offered only by a node that lists `conversationSearch`.
    public let search: TalkSearchStore

    @ObservationIgnored private let source: any TalkSource
    @ObservationIgnored private let retry: RetryPolicy
    @ObservationIgnored private let now: @Sendable () -> Date

    public init(source: any TalkSource, searcher: (any ConversationSearchSource)? = nil, retry: RetryPolicy = .standard, now: @escaping @Sendable () -> Date = { Date() }) {
        search = TalkSearchStore(source: searcher)
        self.source = source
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

    /// Puts the count a read mark was answered with in the row of that conversation: the node's number, and no other row changes.
    public func setUnread(_ count: Int, org: String, team: String, talkWith: String) {
        list = list?.settingUnread(count, org: org, team: team, talkWith: talkWith)
    }

    public func refresh() async {
        let before = loading
        loading = .loading
        do {
            let (source, retry) = (source, retry)
            let me = try await source.me()
            needsSignIn = false
            // A member the node hosts is never the owner: nothing is asked of the node for them, what it says of itself included.
            guard me.guest == nil else { return unavailableAnswer() }
            let about = try await retry.run { try await source.about() }
            guard about.capabilities.contains("agentMessages") else { return unavailableAnswer() }
            canCountUnread = about.capabilities.contains("conversationUnread")
            search.isOffered = about.capabilities.contains("conversationSearch")
            let read = try await retry.run { try await source.conversations() }
            list = read
            readAt = now()
            isAvailable = true
            hasAnswered = true
            loading = .loaded
        } catch NodeError.http(403, _), NodeError.http(404, _) {
            // The node's answer to anyone who is not the owner: nothing to show, and nothing to say.
            unavailableAnswer()
        } catch let error as NodeError where error == .sessionExpired || error == .notSignedIn {
            needsSignIn = true
            loading = .failed(Ja.Desk.signInEnded)
        } catch is CancellationError {
            // A read that was cancelled says nothing: what was there stays.
            loading = before
        } catch {
            loading = .failed(DeskStore.reason(error))
        }
    }

    private func unavailableAnswer() {
        canCountUnread = false
        search.isOffered = false
        list = nil
        readAt = nil
        isAvailable = false
        hasAnswered = true
        loading = .loaded
    }
}
