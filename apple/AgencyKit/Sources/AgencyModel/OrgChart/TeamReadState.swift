import AgencyAPI

/// How one team of the account stands in what the screens read of it.
public struct TeamReadState: Equatable, Sendable {
    public enum Read: Equatable, Sendable {
        /// The first read is still going.
        case loading
        /// The last view of the team that was read; a later read that failed leaves it.
        case ready(TeamSnapshot)
        /// The first read ended and no view was ever kept.
        case failed
    }

    public let team: TeamRef
    public let read: Read
}
