import AgencyAPI
import Foundation

/// Moves the account's read mark of a conversation (`POST …/conversations/<target>/read`): the node keeps one for each conversation of the account, so a reply read here is read on the
/// web too.
public protocol ConversationReadSource: Sendable {
    /// - Returns: the conversation's replies not read after the mark, as the node counts them.
    func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> Int
}

extension NodeClient: ConversationReadSource {}

/// What the node answers a read mark with is kept apart from the list, which it never reads again for it: the count it gives is put in the row of that conversation (`apply`).
/// One for the whole session, so that a node that refused the mark (403) is not asked again by the conversation opened next. The count is the node's, never one of the app's own.
@MainActor
public final class ReadMark {
    /// What became of one try.
    public enum Outcome: Equatable, Sendable {
        /// The node took the mark and gave the count.
        case counted(Int)
        /// Nothing was sent: the node keeps no read marks (it does not list `conversationUnread`), or it refused this account's.
        case notSent
        /// The node does not hold that entry (404): it is let go and never tried again.
        case letGo
        /// The call failed otherwise: it is silent, and the mark is tried again with the next newest entry or when the conversation is opened again.
        case failed
    }

    public private(set) var isRefused = false

    private let source: any ConversationReadSource
    private let isOffered: @MainActor () -> Bool
    private let apply: @MainActor (_ org: String, _ team: String, _ talkWith: String, _ unread: Int) -> Void

    /// - Parameters:
    ///   - isOffered: whether the node lists the capability `conversationUnread`.
    ///   - apply: puts the node's count in the row of the conversation, whatever else the list holds.
    public init(
        source: any ConversationReadSource, isOffered: @escaping @MainActor () -> Bool,
        apply: @escaping @MainActor (_ org: String, _ team: String, _ talkWith: String, _ unread: Int) -> Void
    ) {
        self.source = source
        self.isOffered = isOffered
        self.apply = apply
    }

    public func mark(org: String, team: String, talkWith: String, through entry: String) async -> Outcome {
        guard isOffered(), !isRefused else { return .notSent }
        do {
            let unread = try await source.markConversationRead(org: org, team: team, talkWith: talkWith, through: entry)
            apply(org, team, talkWith, unread)
            return .counted(unread)
        } catch NodeError.http(403, _) {
            isRefused = true
            return .notSent
        } catch NodeError.http(404, _) {
            return .letGo
        } catch {
            return .failed
        }
    }
}
