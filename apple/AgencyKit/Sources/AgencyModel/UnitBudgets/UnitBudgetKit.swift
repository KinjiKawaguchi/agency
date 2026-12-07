import Foundation

/// The reads the 予算 tab of a unit's page draws from: the units' weekly budgets, the spend of the teams under a unit, the funding of the nodes they run on, and the owner's change of a unit's budget.
@MainActor
public struct UnitBudgetKit {
    public let budgets: UnitBudgetsStore
    public let spend: TeamSpendStore
    public let funding: OrgFundingStore
    public let change: UnitBudgetChangeStore

    public init(budgets: UnitBudgetsStore, spend: TeamSpendStore, funding: OrgFundingStore, change: UnitBudgetChangeStore) {
        self.budgets = budgets
        self.spend = spend
        self.funding = funding
        self.change = change
    }

    /// Whether the tab is offered for a unit: one of the reads that can be read keeps it.
    public func access(org: String, unit: String) -> TabAccess {
        UnitBudgetTabAccess.of(weekly: budgets.access(of: org), spend: spend.access(org: org, unit: unit), funding: funding.access(of: org))
    }
}
