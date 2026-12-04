import AgencyAPI
import Foundation

extension ConversationStore {
    /// The end of the thread came into view or left it. The newest entry of the node's, once it has been in view, is what the owner has read.
    public func setEndOnScreen(_ isOnScreen: Bool) {
        guard isEndOnScreen != isOnScreen else { return }
        isEndOnScreen = isOnScreen
        Task { await markNewestRead() }
    }

    /// The app came in front, or went away (another app, the background, the screen locked): what is not in front is not read.
    public func setInFront(_ isInFront: Bool) {
        guard self.isInFront != isInFront else { return }
        self.isInFront = isInFront
        Task { await markNewestRead() }
    }

    /// Moves the account's read mark to the newest entry the node holds, once it has been in view with the app in front and the thread drawn (a thread that is still being read is a bar,
    /// and a bar is not seen). It sends once for each newest entry; a node that refuses the mark is not asked again (`ReadMark`), an entry it does not hold is let go, and any other failure
    /// is silent and is tried again with the next newest entry or when the conversation is opened again. The count it answers is the node's and goes to the list.
    public func markNewestRead() async {
        guard let readMark, isEndOnScreen, isInFront, let answer, answer.readAt != nil, let newest = answer.entries.last?.id, markedThrough != newest else { return }
        markedThrough = newest
        let outcome = await readMark.mark(org: org, team: team, talkWith: talkWith, through: newest)
        if outcome == .failed, markedThrough == newest { markedThrough = nil }
    }
}
