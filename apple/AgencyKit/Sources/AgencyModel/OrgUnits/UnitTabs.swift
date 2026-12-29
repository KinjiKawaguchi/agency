import Foundation

/// The tabs of a unit's page, in the order they are drawn (`web/src/pages/org-chart/model/unitTabs.ts`).
public enum UnitTab: CaseIterable, Hashable, Sendable {
    case state, tasks, budget, goal, results

    public var title: String {
        switch self {
        case .state: Ja.OrgUnits.Page.state
        case .tasks: Ja.OrgUnits.Page.tasks
        case .budget: Ja.OrgUnits.Page.budget
        case .goal: Ja.OrgUnits.Page.goal
        case .results: Ja.OrgUnits.Page.results
        }
    }
}

/// Whether the viewer may have a tab, as its own reads say (the same answers the menu's owner-only pages use): the page asks once and draws only the tabs the viewer can read.
public enum TabAccess: Equatable, Sendable {
    /// Not answered yet.
    case loading
    case available
    /// The node's "not for this viewer" (a 403 on a read only an owner may make): the tab is not offered and nothing is said of it.
    case none
    /// A read that failed for another reason: the tab stays, and its frame says what is the matter.
    case unknown
}

/// The row of tabs of a unit's page, decided once from what each tab needs.
public struct UnitTabRow: Equatable, Sendable {
    /// The tabs the viewer may have, in the fixed order.
    public let tabs: [UnitTab]
    /// Whether the row is drawn: not while an answer is awaited, so that no tab is put in among the others later; once every answer is in, or the wait is over, it comes whole.
    public let isReady: Bool
    /// The tabs whose own answer is still awaited and whose wait is not over.
    private let awaited: Set<UnitTab>

    /// How long a missing answer holds the row; after it the row comes with the tabs not heard of kept, so that a slow read does not leave it a bar for good.
    public static let patience: Duration = .seconds(6)

    /// - Parameters:
    ///   - access: what a tab needs: asked for every tab, in the fixed order.
    ///   - hasWaitedOut: the wait for the answers is over.
    public init(access: (UnitTab) -> TabAccess, hasWaitedOut: Bool) {
        let answers = UnitTab.allCases.map { ($0, access($0)) }
        // Hidden only for `none`: a tab whose answer is awaited, or that failed to be read, is kept.
        tabs = answers.filter { $0.1 != .none }.map(\.0)
        awaited = hasWaitedOut ? [] : Set(answers.filter { $0.1 == .loading }.map(\.0))
        isReady = awaited.isEmpty
    }

    /// The tab to show for the one asked for (the address, or the one last open): that tab when the viewer may have it, else the first they may have, with no complaint. `nil`
    /// when they may have none.
    public func shown(requested: UnitTab?) -> UnitTab? {
        if let requested, tabs.contains(requested) { return requested }
        return tabs.first
    }

    /// The tab whose content is drawn now: the shown tab as soon as its own answer is in, though the row may still wait for the others. `nil` while that answer is awaited.
    /// A tab drawn here stays the shown one: the answers still awaited can only take tabs out of the row, and a tab before it in the row is already answered.
    public func drawn(requested: UnitTab?) -> UnitTab? {
        guard let shown = shown(requested: requested), !awaited.contains(shown) else { return nil }
        return shown
    }
}
