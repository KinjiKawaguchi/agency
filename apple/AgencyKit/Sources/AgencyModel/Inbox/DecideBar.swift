import AgencyAPI
import Foundation

/// What the bar at the bottom of an open request offers, while its box to decide is out of sight (a long exchange read to the end): one button
/// that opens the box, or, once the owner has picked or written something, the button that sends it and, for a request that is decided, a second
/// one that comments alone. The bar is a way to the box and decides nothing by itself.
public struct DecideBar: Equatable, Sendable {
    /// The owner has picked an option, or for a question written an answer: the bar says what the button sends.
    public let isReady: Bool
    /// The label of the main button.
    public let mainLabel: String
    /// A second button that comments without deciding: only for a request that is decided, and only once something is picked or written.
    public let showsComment: Bool

    public init(item: DeskItem, draft: DeskDraft) {
        // What the box offers for this draft, whatever the phone's key or a send in flight: the bar says the same, so that the two cannot differ.
        let controls = ReplyControls(item: item, draft: draft, isSending: false, isDeviceReady: true)
        let isQuestion = item.request.kind == .question
        isReady = controls.canDecide || controls.canComment
        mainLabel = controls.canDecide ? controls.decideLabel : (isQuestion ? Ja.InboxItem.reply : Ja.InboxItem.decideOrComment)
        showsComment = controls.canComment
    }

    /// Whether the bar is shown at all: the viewer can answer the request here, and its box is out of sight.
    public static func isShown(item: DeskItem, boxBottom: CGFloat?) -> Bool {
        guard item.isMine, item.isAnswerableHere, let boxBottom else { return false }
        return boxBottom < visibleMargin
    }

    /// How far above the top of the screen the box has to be before the bar is shown: a box that is half scrolled away still has its buttons in reach.
    static let visibleMargin: CGFloat = 0
}
