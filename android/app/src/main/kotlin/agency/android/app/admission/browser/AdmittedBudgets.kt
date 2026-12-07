package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.budget.*

/** Completion must belong to the same admission and delegate that dispatched the read, as the progress read's. */
internal class AdmittedBudgets(private val source: BudgetReads, private val boundary: OrganizationReadBoundary) : BudgetReads {
    override fun team(org: String, team: String): BudgetRead<TeamBudget> = boundary.admitted { source.team(org, team) }
    override fun units(org: String): BudgetRead<UnitBudgets> = boundary.admitted { source.units(org) }
}

/** The owner's funding reads, under the same boundary as the budget reads. */
internal class AdmittedFunding(private val source: FundingReads, private val boundary: OrganizationReadBoundary) : FundingReads {
    override val offersOrgProgress get() = source.offersOrgProgress
    override fun access(): BudgetRead<Unit> = boundary.admitted { source.access() }
    override fun org(org: String): BudgetRead<BudgetFunding> = boundary.admitted { source.org(org) }
}

/** A sign-in failure ends the admission's reads as the boundary's own failure does; any other answer is the read's. */
private fun <T> OrganizationReadBoundary.admitted(read: () -> BudgetRead<T>): BudgetRead<T> = try {
    read { read().also { if (it is BudgetRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED) } }
} catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }
