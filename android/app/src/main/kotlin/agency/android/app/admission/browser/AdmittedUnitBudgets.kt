package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.budget.*

/** Budget outcomes must belong to the admission and delegate that dispatched the read. */
internal class AdmittedUnitBudgets(private val source: UnitBudgetReads,
    private val boundary: OrganizationReadBoundary) : UnitBudgetReads {
    override fun units(org: String) = guarded { source.units(org) }
    override fun team(org: String, team: String) = guarded { source.team(org, team) }
    override fun funding(org: String) = guarded { source.funding(org) }

    private fun <T> guarded(read: () -> BudgetRead<T>): BudgetRead<T> = try {
        boundary.read {
            read().also {
                if (it is BudgetRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }
}
