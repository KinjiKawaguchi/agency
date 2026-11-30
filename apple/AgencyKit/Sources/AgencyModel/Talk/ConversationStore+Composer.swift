import AgencyProtocol
import Foundation

extension ConversationStore {
    /// What a message may hold, in characters, as the node counts them.
    public static let characterLimit = MessageBody.maxTextLength

    /// Words heard by voice input go at the end of what is written, after `separator` when it does not end in a space. Dictation only writes the draft: the
    /// owner reads it and sends it with the same press as typed words. Not while a message is being signed: what came late is let go and is never in the next.
    public func appendDictated(_ words: String, separator: String) {
        let heard = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !heard.isEmpty, !isSigning else { return }
        draft += (draft.isEmpty || draft.last?.isWhitespace == true) ? heard : separator + heard
    }

    /// How many characters the words would be signed with: trimmed, as the node counts them.
    public var characterCount: Int { MessageBody.trimmed(draft).unicodeScalars.count }
}
