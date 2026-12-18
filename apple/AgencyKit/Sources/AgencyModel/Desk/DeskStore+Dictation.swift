import Foundation

extension DeskStore {
    /// Whether words heard by voice may be written into the note of a request: the same requests whose note can be typed in (the owner's own, of a kind this app answers) and not
    /// while a decision of it is being signed, so that what is heard late is never in the one that is sent.
    public func canDictate(into id: String) -> Bool {
        guard let item = item(id) else { return false }
        return item.isMine && item.isAnswerableHere && !sending.contains(id)
    }

    /// Words heard by voice input go at the end of the note, after `separator` when it does not end in a space. Dictation only writes the draft: the owner reads it and
    /// sends it with the same buttons as typed words.
    public func appendDictated(_ words: String, separator: String, to id: String) {
        let heard = words.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !heard.isEmpty, canDictate(into: id) else { return }
        let note = draft(for: id).text
        setText((note.isEmpty || note.last?.isWhitespace == true) ? note + heard : note + separator + heard, for: id)
    }
}
