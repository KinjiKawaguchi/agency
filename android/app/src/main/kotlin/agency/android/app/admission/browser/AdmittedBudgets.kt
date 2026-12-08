package agency.android.app.admission.browser

import agency.android.client.organization.budget.*

/** Completion must belong to the same admission and delegate that dispatched the read, as the progress read's. */
internal class AdmittedBudgets(private val source: BudgetReads, private val boundary: OrganizationReadBoundary) : BudgetReads {
    override fun team(org: String, team: String): BudgetRead<TeamBudget> = boundary.admittedBudget { source.team(org, team) }
    override fun units(org: String): BudgetRead<UnitBudgets> = boundary.admittedBudget { source.units(org) }
}

/** The owner's funding read, under the same boundary as the budget reads. */
internal class AdmittedFunding(private val source: FundingReads, private val boundary: OrganizationReadBoundary) : FundingReads {
    override fun org(org: String): BudgetRead<BudgetFunding> = boundary.admittedBudget { source.org(org) }
}

private fun <T> OrganizationReadBoundary.admittedBudget(call: () -> BudgetRead<T>): BudgetRead<T> =
    admitted({ BudgetRead.Failed(it) }, { (it as? BudgetRead.Failed)?.reason }, call)
