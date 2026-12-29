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
    /// The owner's plugins, which the 状態 and 目標 tabs and the tree's "!" draw; `nil` offers none.
    public let plugins: UnitPluginsStore?
    /// What the teams report of what moved, which the page of a member draws as their recent activity; `nil` offers none.
    public let activity: ActivityStreamStore?
    /// Which version of the org's definition each node holds, which the tree's foot draws; `nil` offers none.
    public let convergence: ConvergenceStore?

    /// The owner's say in who may write to a team's agents, which the 状態 tab draws; `nil` offers none.
    public let talkCustody: TalkCustodyStore?

    public init(
        tickets: TicketsStore, outcomes: OutcomesStore? = nil, budgets: UnitBudgetKit? = nil, plugins: UnitPluginsStore? = nil, activity: ActivityStreamStore? = nil,
        convergence: ConvergenceStore? = nil, talkCustody: TalkCustodyStore? = nil
    ) {
        self.talkCustody = talkCustody
        self.activity = activity
        self.convergence = convergence
        self.tickets = tickets
        self.outcomes = outcomes
        self.budgets = budgets
        self.plugins = plugins
    }
}
