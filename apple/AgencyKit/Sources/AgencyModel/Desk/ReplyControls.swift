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
    /// The button that the keyboard's send key (⌘ Return) presses, when one may be: a request with no options is answered by its main button; a request with options and nothing
    /// picked is commented on by its comment button. With an option picked the key does nothing, so that a decision is never one key away from a note being written.
    public let keyboardSend: KeyboardSend?

    public enum KeyboardSend: Equatable, Sendable {
        case answer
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

        canPick = !isLocked
        canDecide = !isLocked && !isHeld && isDeviceReady && over == 0 && (hasOptions ? picked != nil : hasText)
        showsComment = hasOptions
        canComment = !isLocked && !isHeld && isDeviceReady && over == 0 && hasOptions && hasText
        overLimit = over
        keyboardSend = hasOptions ? (picked == nil ? .comment : nil) : .answer
        let isQuestion = request.kind == .question
        decideLabel = picked.map { isQuestion ? Ja.InboxItem.replyWith($0.text) : Ja.InboxItem.decideWith($0.text) } ?? (isQuestion ? Ja.InboxItem.reply : Ja.InboxItem.decide)
    }
}
