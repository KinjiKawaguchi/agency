import Foundation

/// The pages of the organization entry: the tree of units with the unit's page beside it, and, until the budget of a unit's page carries them, the costs.
public enum OrganizationPage: CaseIterable, Hashable, Sendable {
    case units, costs

    public var title: String {
        switch self {
        case .units: Ja.OrgUnits.title
        case .costs: Ja.Tabs.costs
        }
    }
}
