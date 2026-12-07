import AgencyAPI
import Foundation

/// A ticket a priority decision is about: the org team whose runtime answered for it, and the target the decision names.
public struct TicketLine: Equatable, Identifiable, Sendable {
    /// The org team and the reference: a reference is the team's harness's own, so two teams may use the same one.
    public let id: String
    /// The org and the org team whose runtime answered for it: a priority decision goes to that team, whose runtime writes the board.
    public let org: String
    public let team: String
    /// The target a priority decision names, given by the runtime only for a ticket whose priority it can write: no pick is offered without
    /// it, and none is made up.
    public let prioritizeWith: String?
    /// What the decision says it is about.
    public let title: String

    init(org: String, team: String, ticket: Ticket) {
        id = "\(team)/\(ticket.rawRef)"
        self.org = org
        self.team = team
        prioritizeWith = ticket.prioritizeWith
        title = ticket.title
    }
}
