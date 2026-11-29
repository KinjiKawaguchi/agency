import AgencyProtocol
import Foundation

extension ConversationStore {
    /// What a message may hold, in characters, as the node counts them.
    public static let characterLimit = MessageBody.maxTextLength

    /// How many characters the words would be signed with: trimmed, as the node counts them.
    public var characterCount: Int { MessageBody.trimmed(draft).unicodeScalars.count }
}
