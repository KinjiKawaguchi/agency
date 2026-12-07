import Foundation

/// The owner's reads the page of a unit draws its tabs from: the tasks, the numbers and the budgets. One value is handed down from the session to the tabs, so that a tab that needs
/// another read adds a field here and the views between do not change.
@MainActor
public struct UnitPageKit {
    /// The owner's tickets, which the タスク tab draws and which says whether the tab is offered.
    public let tickets: TicketsStore
    /// The owner's numbers, which the 成果 and 目標 tabs draw; `nil` offers none.
    public let outcomes: OutcomesStore?
    /// The weekly budget of each unit, which the 予算 tab draws; `nil` offers none.
    public let budgets: UnitBudgetKit?

    public init(tickets: TicketsStore, outcomes: OutcomesStore? = nil, budgets: UnitBudgetKit? = nil) {
        self.tickets = tickets
        self.outcomes = outcomes
        self.budgets = budgets
    }
}
