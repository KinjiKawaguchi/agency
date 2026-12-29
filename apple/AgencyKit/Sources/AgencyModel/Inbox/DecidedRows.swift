import AgencyAPI
import AgencyProtocol
import Foundation

/// One row of what the owner decided lately. A decision leaves the list the moment it is made and is a row here at once, with nothing said of how far it
/// has got (not signing, not sending, not undelivered, not delivered): a row says only what was chosen, and, when it did not get through, that it did not.
public struct DecidedRow: Identifiable, Equatable, Sendable {
    public enum Outcome: Equatable, Sendable {
        /// Nothing to say: the decision was made, and is on its way or has arrived.
        case made
        /// It did not get through. The reason is as the node or the network gave it; a decision kept on this device is sent again while another try may mend
        /// it, and, when the node received it and refused it for good, only discarded (sending it again would be refused again; the request comes back on the
        /// list with what was written).
        case failed(reason: String?, canSendAgain: Bool, canDiscard: Bool)
    }

    /// The decision envelope's id.
    public let id: String
    public let org: String
    public let team: String
    public let title: String
    /// What was chosen, or that it was a comment.
    public let line: String?
    public let at: Date
    public let outcome: Outcome
    /// When the next try is due, for a decision kept here that is sent again by itself; none for any other row.
    public let retryAt: Date?
    /// Whether the decision is kept on this device and the node has not taken it, as against one the node lists.
    public let isKept: Bool
    /// Whether it stopped on this device because its signature is older than the protocol allows: it was not sent, and no node refused it.
    public let isExpired: Bool
    /// Whether it was sent with no option picked: it may be a comment, whose request never left the list.
    public let isWordsOnly: Bool

    public var isFailed: Bool {
        if case .failed = outcome { true } else { false }
    }

    /// What a row that is sent again by itself says, in the words of a message that waits: not that it was refused, and nothing of a button it has not got.
    /// None for a row that was refused, and for one that did not fail.
    public func waitingLine(at now: Date) -> String? {
        guard case .failed(_, canSendAgain: true, canDiscard: false) = outcome else { return nil }
        let seconds = retryAt.map { WireNumber.rounded($0.timeIntervalSince(now), .up) } ?? 0
        return Ja.Talk.Kept.retrying(nextInSeconds: max(seconds, 0))
    }

    /// A line under the row's title and what was chosen: a sentence of the app's, or the reason as the node or the network gave it.
    public enum Detail: Equatable, Sendable {
        case said(String)
        case reason(String)
    }

    /// Whether the decision waits for the sign-in: it is kept here, the sign-in is gone, and it is not one the node refused for good (that waits for the owner, not for the sign-in).
    public func isWaitingForSignIn(_ pause: DecidedPause) -> Bool {
        guard pause.isSignInEnded, isKept else { return false }
        if case .failed(_, _, canDiscard: true) = outcome { return false }
        return true
    }

    /// What the row says of how it stands, top to bottom; nothing for a decision that was made and is on its way.
    /// - While the sign-in is gone nothing is sent, so no time is told: a row that waits alone says why, and a group says it once at its head (`DecidedPause.headLine`).
    /// - A decision kept here that will be tried again says when, then the reason of the last try as it was given.
    /// - One the node refused says so, the reason, and what discarding does; one that stopped for its age says that instead of a refusal.
    /// - A refusal the team's node made later, told by the node's list, says whose it was and the reason.
    public func details(at now: Date, pause: DecidedPause) -> [Detail] {
        if isWaitingForSignIn(pause) { return pause.place == .row ? [.said(Ja.InboxItem.decidedSignInEnded)] : [] }
        guard case .failed(let reason, let canSendAgain, let canDiscard) = outcome else { return [] }
        if canDiscard { return [.said(isExpired ? Ja.InboxItem.decidedExpired : Ja.InboxItem.decidedRefused)] + (reason.map { [.reason($0)] } ?? []) + [.said(isWordsOnly ? Ja.InboxItem.discardWordsNote : Ja.InboxItem.discardNote)] }
        if canSendAgain { return (waitingLine(at: now).map { [.said($0)] } ?? []) + (reason.map { [.reason($0)] } ?? []) }
        return [.said(Ja.Recent.refusedDetail(reason ?? ""))]
    }
}

/// Where the sentence that sending waits for a sign-in is said, for the decisions of one group: once at the head when several wait together, on the row when one stands
/// alone, and nowhere when the sign-in is not gone.
public struct DecidedPause: Equatable, Sendable {
    public enum Place: Equatable, Sendable { case none, row, head }

    public let isSignInEnded: Bool
    public let place: Place

    public init(isSignInEnded: Bool, rows: [DecidedRow]) {
        self.isSignInEnded = isSignInEnded
        let draft = DecidedPause(isSignInEnded: isSignInEnded, place: .none)
        let waiting = rows.filter { $0.isWaitingForSignIn(draft) }.count
        place = waiting == 0 ? .none : waiting == 1 ? .row : .head
    }

    private init(isSignInEnded: Bool, place: Place) {
        self.isSignInEnded = isSignInEnded
        self.place = place
    }

    /// The sentence at the head of the group, when several decisions wait together.
    public var headLine: String? { place == .head ? Ja.InboxItem.decidedSignInEnded : nil }
}

public enum DecidedRows {
    /// The rows, the newest first: the decisions kept on this device (they are on the list of decisions at once, and stay until the node has taken them) and
    /// the node's own list of the last decisions, without those that are both. A decision the node refused for good is a row that did not get through, with its
    /// reason; one it holds for the team to take, or has taken, says nothing of how far it has got.
    public static func rows(pending: [PendingDecision], recent: [DecisionEntry]) -> [DecidedRow] {
        let kept = pending.map(row)
        let keptIDs = Set(pending.map(\.id))
        let logged = recent.filter { !keptIDs.contains($0.id) }.map(row)
        return (kept + logged).sorted { $0.at > $1.at }
    }

    /// What the kind, the words and the places leave of the rows. A decision that did not get through is always left: nothing hides it, for the team does
    /// not act on a decision that was never sent, and the owner is the one who can send it again.
    public static func shown(_ rows: [DecidedRow], filter: InboxFilter, query: InboxQuery) -> [DecidedRow] {
        rows.filter { $0.isFailed || (filter == .all && query.matches($0)) }
    }

    /// What the group draws: every row, or, when the group is folded, the rows that did not get through (a fold is the count of the rest).
    public static func visible(_ shown: [DecidedRow], isFolded: Bool) -> [DecidedRow] {
        isFolded ? shown.filter(\.isFailed) : shown
    }

    private static func row(_ entry: PendingDecision) -> DecidedRow {
        let outcome: DecidedRow.Outcome = entry.failure.map {
            .failed(reason: entry.shownReason(of: $0).nonEmpty.map(NodeLabel.shown), canSendAgain: !$0.isFinal, canDiscard: $0.isFinal)
        } ?? .made
        return DecidedRow(
            id: entry.id, org: entry.org, team: entry.team, title: entry.title ?? entry.target, line: entry.chosenWords, at: entry.createdAt, outcome: outcome,
            retryAt: entry.failure?.isFinal == false ? entry.nextAttemptAt : nil, isKept: true, isExpired: entry.isExpired,
            isWordsOnly: entry.choice == nil
        )
    }

    private static func row(_ entry: DecisionEntry) -> DecidedRow {
        let outcome: DecidedRow.Outcome
        if case .refused(let message) = entry.state {
            outcome = .failed(reason: message.nonEmpty.map(NodeLabel.shown), canSendAgain: false, canDiscard: false)
        } else {
            outcome = .made
        }
        return DecidedRow(
            id: entry.id, org: entry.org, team: entry.team, title: entry.title ?? entry.target, line: entry.summaryWords, at: entry.decidedAt.date, outcome: outcome, retryAt: nil, isKept: false, isExpired: false, isWordsOnly: entry.choice == nil
        )
    }
}

private extension String {
    var nonEmpty: String? { trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? nil : self }
}

extension DeskStore {
    /// What the owner decided lately, as the inbox's last group: what is kept on this device and what the node lists.
    public var decidedRows: [DecidedRow] { DecidedRows.rows(pending: outbox.entries, recent: recent) }
}

extension InboxQuery {
    /// Whether a row of what was decided lately is left by the words and the places. A drafter is not asked of it: a decision has none.
    public func matches(_ row: DecidedRow) -> Bool {
        guard drafters.isEmpty, allows(org: row.org, team: row.team) else { return false }
        return !isSearching || [row.title, row.line ?? ""].contains { Self.contains($0, words) }
    }
}
