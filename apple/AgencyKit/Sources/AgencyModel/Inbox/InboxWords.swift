import AgencyAPI
import Foundation

/// The sentence at the top of the inbox: how many requests wait for the owner, and how many members are waiting for them. The changes to sign
/// are asked of the owner too, so they are counted with the requests.
public struct InboxSummary: Equatable, Sendable {
    /// The requests the owner has to decide and the changes they have to sign.
    public let requests: Int
    /// The members who cannot go on until the owner answers.
    public let waiting: Int

    /// - Parameters:
    ///   - situation: what the pile says of itself, for the teams it shows.
    ///   - signatures: how many changes to sign are shown with it.
    public init(situation: Situation, signatures: Int) {
        requests = situation.mine + signatures
        waiting = situation.waitingOnYou
    }

    public var sentence: String { Ja.Inbox.summary(requests: requests, waiting: waiting) }
}

/// What a card of the inbox says besides its title, as functions of the request: when it last moved, whom it waits for, whom it is answered for.
public enum InboxCardWords {
    /// The last thing that happened to it: the newest message of its thread, else when it was made.
    public static func lastMoved(_ item: DeskItem) -> Instant {
        item.request.thread?.last?.at ?? item.request.createdAt
    }

    /// Who drafted it, and how many members cannot go on until it is decided; for someone else's, that it waits for them, by name when the node gives one.
    public static func line(of item: DeskItem) -> String {
        guard item.isMine else { return item.deciderName.map(Ja.Inbox.othersWaiting) ?? Ja.Inbox.othersWaitingUnnamed }
        var parts = [Ja.Inbox.from(item.drafterName)]
        if !item.blockedPeople.isEmpty { parts.append(Ja.Inbox.membersWaiting(item.blockedPeople.count)) }
        return parts.joined(separator: " · ")
    }

    /// Whom the viewer answers it for, when it is addressed to a seat or an external party.
    public static func answerLine(of item: DeskItem) -> String? {
        item.answersFor.map(Ja.Desk.answerFor)
    }
}
