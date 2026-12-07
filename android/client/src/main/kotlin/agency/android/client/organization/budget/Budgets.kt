package agency.android.client.organization.budget

import agency.android.client.node.Failure

/**
 * This week's spend against the weekly budgets (docs/protocol.md, "Budget" and "Units' budgets"), read only from the admitted
 * home node. The node works out the week, the states and every sum; nothing here compares a spend with a budget.
 */
interface BudgetReads {
    /** `GET /api/orgs/<org>/teams/<team>/budget`, on a node that lists `budget`. */
    fun team(org: String, team: String): BudgetRead<TeamBudget>
    /** `GET /api/orgs/<org>/budget`, on a node that lists `unitBudgets`. */
    fun units(org: String): BudgetRead<UnitBudgets>
}

sealed interface BudgetRead<out T> {
    data class Ready<T>(val answer: T) : BudgetRead<T>
    /** Nothing to show: a guest, a node without the capability, an org of no account, or a route that answered 403 or 404. */
    data object Denied : BudgetRead<Nothing>
    data class Failed(val reason: Failure) : BudgetRead<Nothing>
}

enum class BudgetState(internal val wire: String) { OK("ok"), WARNING("warning"), OVER("over") }

/** One team's week (`weekStart`, the answering node's Monday) and its org's planned budget, as the node gave them. */
data class TeamBudget(val weekStart: String, val team: BudgetPart, val org: BudgetPart)

/**
 * `capUsd` is absent when there is no plan, never 0. A `partial` team's spend is not known (its 0 says nothing); a `partial`
 * org's is a lower bound.
 */
data class BudgetPart(val spentUsd: Double, val capUsd: Long?, val state: BudgetState, val partial: Boolean)

/** Every unit's row in the order of the definition, and the org's (`total`). */
data class UnitBudgets(val org: String, val weekStart: String, val generatedAt: String, val total: UnitBudget, val units: List<UnitBudget>)

/**
 * `unit` is absent only on the org's row. A row with no `capUsd` has no budget and no `state`. `givenUsd` is what the unit gave
 * the units below it (absent when none below has a budget); `exceeded` says the node found it above `capUsd`. A `partial`
 * spend is a lower bound.
 */
data class UnitBudget(val unit: String?, val spentUsd: Double, val capUsd: Long?, val state: BudgetState?, val partial: Boolean,
    val givenUsd: Long?, val exceeded: Boolean)
