import Foundation

/// The two reads the 予算 tab of a unit's page draws from: the units' weekly budgets, and the spend of the teams under a unit.
@MainActor
public struct UnitBudgetKit {
    public let budgets: UnitBudgetsStore
    public let spend: TeamSpendStore

    public init(budgets: UnitBudgetsStore, spend: TeamSpendStore) {
        self.budgets = budgets
        self.spend = spend
    }

    /// Whether the tab is offered for a unit: one of the two reads that can be read keeps it.
    public func access(org: String, unit: String) -> TabAccess {
        UnitBudgetTabAccess.of(weekly: budgets.access(of: org), spend: spend.access(org: org, unit: unit))
    }
}
