import AgencyAPI
import Foundation

/// One post of an open request: the drafter's first explanation, or a message after it, from the owner or from the one who drafted it.
public struct Post: Identifiable, Equatable, Sendable {
    public let id: Int
    /// Who wrote it: "あなた" for the owner's own, else the person's label or the runtime's name.
    public let who: String
    public let isFromViewer: Bool
    public let at: Instant
    /// Its words, without the line of the place of the request's page it is about.
    public let text: String
    /// What the owner chose with it, when the message was a decision; the post says so.
    public let choice: String?
    /// The place of the request's page it is about, as its first line names it (docs/protocol.md, "Comments").
    public var place: PagePlace? = nil
}

/// The posts of a request as the screen draws them: the newest first, and the drafter's first explanation last, with only the newest few of the
/// others shown until the owner asks for the rest.
public struct PostFeed: Equatable, Sendable {
    /// How many of the newest posts are shown before the older ones are folded.
    public static let shownCount = 6

    /// The first explanation.
    public let first: Post
    /// Every message after it, newest first.
    public let all: [Post]
    public let isExpanded: Bool

    /// - Parameter pending: the owner's comments the node has not taken yet, oldest first (`DeskStore.pendingComments`): they stand at the top of the thread as the owner's own posts.
    public init(item: DeskItem, isExpanded: Bool = false, pending: [PendingDecision] = []) {
        let request = item.request
        first = Post(id: 0, who: item.drafterName, isFromViewer: false, at: request.createdAt, text: request.context, choice: nil)
        let sent = (request.thread ?? []).count
        let waiting: [Post] = pending.enumerated().map { index, comment in
            let placed = PagePlaces.placed(comment.text)
            return Post(id: sent + index + 1, who: Ja.InboxItem.you, isFromViewer: true, at: Instant(comment.createdAt), text: placed.body, choice: nil, place: placed.place)
        }.reversed()
        let atNode: [Post] = (request.thread ?? []).enumerated().map { index, message in
            let isFromViewer = item.threadIsFromViewer.indices.contains(index) && item.threadIsFromViewer[index]
            let who = isFromViewer ? Ja.InboxItem.you : (item.threadAuthors.indices.contains(index) ? item.threadAuthors[index] : message.shownFrom)
            let placed = PagePlaces.placed(message.text)
            return Post(id: index + 1, who: who, isFromViewer: isFromViewer, at: message.at, text: placed.body, choice: message.choice, place: placed.place)
        }.reversed()
        all = waiting + atNode
        self.isExpanded = isExpanded
    }

    /// The messages drawn above the first explanation, newest first.
    public var shown: [Post] { isExpanded ? all : Array(all.prefix(Self.shownCount)) }
    /// How many older messages are folded away.
    public var hiddenCount: Int { all.count - shown.count }
    /// A long exchange has a way to the first explanation.
    public var hasJump: Bool { all.count > Self.shownCount }
    /// The older messages were shown and can be folded again.
    public var canFold: Bool { isExpanded && hasJump }
}
