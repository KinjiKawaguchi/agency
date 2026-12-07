package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.budget.*

/** Completion must belong to the same admission and delegate that dispatched the read, as the progress read's. */
internal class AdmittedBudgets(private val source: BudgetReads, private val boundary: OrganizationReadBoundary) : BudgetReads {
    override fun team(org: String, team: String): BudgetRead<TeamBudget> = admitted { source.team(org, team) }
    override fun units(org: String): BudgetRead<UnitBudgets> = admitted { source.units(org) }

    private fun <T> admitted(read: () -> BudgetRead<T>): BudgetRead<T> = try {
        boundary.read {
            read().also { if (it is BudgetRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED) }
        }
    } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }
}
