import Foundation

/// The pages of the organization tab, in the web client's order: the org chart, the tickets, and the participants and work.
public enum OrganizationPage: CaseIterable, Hashable, Sendable {
    case orgChart, tickets, people

    public var title: String {
        switch self {
        case .orgChart: Ja.Tabs.orgChart
        case .tickets: Ja.Tabs.tickets
        case .people: Ja.Tabs.people
        }
    }

    /// The pages on offer: the tickets only once the node has let the owner read them (`TicketsStore.isAvailable`), with nothing said
    /// otherwise.
    public static func pages(isTicketsAvailable: Bool) -> [OrganizationPage] {
        isTicketsAvailable ? allCases : [.orgChart, .people]
    }

    /// The page to draw, and the one the switch shows selected: the chosen one when it is on offer, else the org chart, so that the switch
    /// never holds a page that is not one of its own.
    public static func shown(_ chosen: OrganizationPage, isTicketsAvailable: Bool) -> OrganizationPage {
        pages(isTicketsAvailable: isTicketsAvailable).contains(chosen) ? chosen : .orgChart
    }
}
