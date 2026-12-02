import AgencyProtocol
import Foundation

/// How far a note or comment is over what the node takes. The node counts Unicode scalar values of the text that is signed, which is the
/// text trimmed at both ends, so the screen counts the same way and agrees with the node at the edge.
public enum CommentLimit {
    /// What a note may hold, in characters; it follows the envelope.
    public static let characters = DecisionEnvelope.maxTextLength

    /// How many characters over the limit `text` is once trimmed; 0 at the limit and below it.
    public static func over(_ text: String) -> Int {
        let count = text.trimmingCharacters(in: .whitespacesAndNewlines).unicodeScalars.count
        return max(0, count - characters)
    }
}
