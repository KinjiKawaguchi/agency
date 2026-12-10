import AgencyAPI
import Foundation

/// The one quiet line at the top of the inbox, for the cases where what the list shows may not be what a team's node says now. It is never a line about a copy that is fine,
/// and it says nothing while the inbox is loading, for a refused read, or for a sign-in that has ended (those have their own words). The oldest copy whose refresh failed comes
/// first, then a copy that was never read.
public enum InboxNotice: Equatable, Sendable {
    /// A copy whose refresh failed, from the oldest such copy's reading.
    case copy(since: Date)
    /// A copy that has not been read once.
    case unread

    /// `nil` when nothing is to be said: no team is a copy, or every copy was read and its refresh did not fail.
    public init?(teams: [Team]) {
        var failedSince: [Date] = []
        var isUnread = false
        for team in teams {
            guard case .replica(let fetchedAt, _, _, _) = team.source else { continue }
            guard let fetchedAt else {
                isUnread = true
                continue
            }
            if team.isUnreachable { failedSince.append(fetchedAt.date) }
        }
        if let oldest = failedSince.min() {
            self = .copy(since: oldest)
        } else if isUnread {
            self = .unread
        } else {
            return nil
        }
    }

    public func words(now: Date) -> String {
        switch self {
        case .copy(let since): Ja.Desk.noticeCopy(when: Ago.text(from: since, now: now))
        case .unread: Ja.Desk.noticeUnread
        }
    }
}
