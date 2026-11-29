import Foundation

/// The pages of the organization tab, in the web client's order: the org chart, the tickets, the participants and work, and the talk with agents.
public enum OrganizationPage: CaseIterable, Hashable, Sendable {
    case orgChart, tickets, people, talk

    public var title: String {
        switch self {
        case .orgChart: Ja.Tabs.orgChart
        case .tickets: Ja.Tabs.tickets
        case .people: Ja.Tabs.people
        case .talk: Ja.Talk.menu
        }
    }

    /// The pages on offer: the tickets only once the node has let the owner read them (`TicketsStore.isAvailable`), and the talk only once it has let
    /// the owner read the agents to talk to (`TalkStore.isAvailable`), with nothing said otherwise.
    public static func pages(isTicketsAvailable: Bool, isTalkAvailable: Bool = false) -> [OrganizationPage] {
        allCases.filter { page in
            switch page {
            case .tickets: isTicketsAvailable
            case .talk: isTalkAvailable
            case .orgChart, .people: true
            }
        }
    }

    /// The page to draw, and the one the switch shows selected: the chosen one when it is on offer, else the org chart, so that the switch
    /// never holds a page that is not one of its own.
    public static func shown(_ chosen: OrganizationPage, isTicketsAvailable: Bool, isTalkAvailable: Bool = false) -> OrganizationPage {
        pages(isTicketsAvailable: isTicketsAvailable, isTalkAvailable: isTalkAvailable).contains(chosen) ? chosen : .orgChart
    }
}
