import Foundation

/// The pages of the organization entry: the org chart, the tree of units, the tasks, the participants and work, and, until each unit's own page carries them, the team overview and the
/// results (the costs, the evaluation and the outcomes). The talk with agents is an entry of its own.
public enum OrganizationPage: CaseIterable, Hashable, Sendable {
    case orgChart, units, tickets, people, overview, results

    public var title: String {
        switch self {
        case .orgChart: Ja.Tabs.orgChart
        case .units: Ja.OrgUnits.title
        case .tickets: Ja.Tabs.tickets
        case .people: Ja.Tabs.people
        case .overview: Ja.Tabs.overview
        case .results: Ja.Tabs.results
        }
    }

    /// The pages on offer: the tasks only once the node has let the owner read them (`TicketsStore.isAvailable`), and the tree of units only once the node's chart of some org
    /// has been read and is written in units (`OrgChartStore.hasUnits`), with nothing said otherwise. An org chosen on the page that is not in units says so there.
    public static func pages(isTicketsAvailable: Bool, hasUnits: Bool = false) -> [OrganizationPage] {
        allCases.filter { page in
            switch page {
            case .tickets: isTicketsAvailable
            case .units: hasUnits
            case .orgChart, .people, .overview, .results: true
            }
        }
    }

    /// The page to draw, and the one the switch shows selected: the chosen one when it is on offer, else the org chart, so that the switch
    /// never holds a page that is not one of its own.
    public static func shown(_ chosen: OrganizationPage, isTicketsAvailable: Bool, hasUnits: Bool = false) -> OrganizationPage {
        pages(isTicketsAvailable: isTicketsAvailable, hasUnits: hasUnits).contains(chosen) ? chosen : .orgChart
    }
}
