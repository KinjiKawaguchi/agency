import AgencyAPI
import Foundation

/// What the owner can press for one open request, given what they have picked and typed. The screen
/// only draws it, so the rules are tested here.
public struct ReplyControls: Equatable, Sendable {
    /// The options can be picked.
    public let canPick: Bool
    /// The main button: decide, or answer when the request has no options.
    public let canDecide: Bool
    /// The comment button: text and no decision. Only for a request that has options.
    public let showsComment: Bool
    public let canComment: Bool
    /// How many characters the note is over what the node takes: nothing is sent while it is more than 0.
    public let overLimit: Int
    /// What the main button says: the verb, and with an option picked, that option.
    public let decideLabel: String
    /// An option of the request is picked.
    public let hasPicked: Bool

    /// Whether the comment box and the button to decide are shown. A box that chooses first (the decide menu over a request's page) shows them once an option is chosen, and a second press of
    /// that option takes the choice back and closes them; a request with no options has only them, and a box that does not choose first always shows them.
    public func showsWriting(choosesFirst: Bool) -> Bool {
        !choosesFirst || !showsComment || hasPicked
    }

    /// The button Command-Return presses, as the web's Cmd or Ctrl and Enter does: words with no option picked, on a request that has options, are a comment; anything
    /// else is the main button's. The key sends only when that button could.
    public let returnSends: ReplyButton

    /// One of the box's two buttons.
    public enum ReplyButton: Equatable, Sendable {
        case decide
        case comment
    }

    /// - Parameter isDeviceReady: this phone's key is added to the org, so a decision can be signed.
    ///   Picking and typing stay possible without it; sending does not.
    /// - Parameter isHeld: the explanation is not the one the owner was shown, and deciding waits until they have read it: nothing is sent, but picking and typing stay.
    public init(item: DeskItem, draft: DeskDraft, isSending: Bool, isDeviceReady: Bool, isHeld: Bool = false) {
        let request = item.request
        let isLocked = !item.isMine || !item.isAnswerableHere || isSending
        let hasText = !draft.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        let hasOptions = !request.options.isEmpty
        let over = CommentLimit.over(draft.sentText)
        let picked = draft.optionKey.flatMap { key in request.options.first { $0.key == key } }

        hasPicked = picked != nil
        canPick = !isLocked
        canDecide = !isLocked && !isHeld && isDeviceReady && over == 0 && (hasOptions ? picked != nil : hasText)
        showsComment = hasOptions
        canComment = !isLocked && !isHeld && isDeviceReady && over == 0 && hasOptions && hasText
        overLimit = over
        returnSends = hasOptions && picked == nil ? .comment : .decide
        let isQuestion = request.kind == .question
        decideLabel = picked.map { isQuestion ? Ja.InboxItem.replyWith($0.text) : Ja.InboxItem.decideWith($0.text) } ?? (isQuestion ? Ja.InboxItem.reply : Ja.InboxItem.decide)
    }
}
