package agency.android.client.organization.budget

import agency.android.client.node.Failure

/** Independent home-node reads; a denial of funding never hides a readable unit budget. */
interface UnitBudgetReads {
    fun units(org: String): BudgetRead<UnitBudgets>
    fun team(org: String, team: String): BudgetRead<TeamBudget>
    fun funding(org: String): BudgetRead<BudgetFunding>
}
sealed interface BudgetRead<out T> {
    data class Ready<T>(val value: T) : BudgetRead<T>
    data object Denied : BudgetRead<Nothing>
    data class Failed(val reason: Failure) : BudgetRead<Nothing>
}
data class UnitBudgets(val org: String, val weekStart: String, val total: BudgetAmount, val units: List<UnitBudget>)
data class UnitBudget(val unit: String, val amount: BudgetAmount, val given: Long?, val exceeded: Boolean)
data class BudgetAmount(val spent: Double, val cap: Long?, val state: String?, val partial: Boolean)
data class TeamBudget(val weekStart: String, val team: BudgetAmount)
data class BudgetFunding(val nodes: List<FundingNode>, val thresholds: Map<String, Int>)
data class FundingNode(val origin: String, val label: String, val isHome: Boolean, val reading: FundingReading)
sealed interface FundingReading {
    data class Read(val sources: List<FundingSource>) : FundingReading
    data object NotShown : FundingReading
    data object NotOffered : FundingReading
    data object Unreachable : FundingReading
}
data class FundingSource(val id: String, val label: String, val kind: String,
    val windows: List<FundingWindow>, val sameAs: List<SameSource>)
data class FundingWindow(val name: String, val utilization: Int, val resetsAt: String)
data class SameSource(val origin: String, val source: String)
