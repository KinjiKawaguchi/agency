package agency.android.app.admission.browser

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.organization.*

/** Checks the owning admission at both sides of each blocking read. */
internal interface OrganizationReadBoundary {
    fun <T> read(block: () -> T): T
}

internal class AdmittedOrganizations(
    private val source: Organizations, private val boundary: OrganizationReadBoundary,
) : Organizations {
    override val unitTasks get() = boundary.read { source.unitTasks?.let { AdmittedUnitTasks(it, boundary) } }
    override val projectProgress get() = boundary.read { source.projectProgress?.let { AdmittedProjectProgress(it, boundary) } }
    override val budgets get() = boundary.read { source.budgets?.let { AdmittedBudgets(it, boundary) } }
    override val funding get() = boundary.read { source.funding?.let { AdmittedFunding(it, boundary) } }
    override val outcomes get() = boundary.read { source.outcomes?.let { AdmittedOutcomes(it, boundary) } }
    override val unitStates get() = boundary.read { source.unitStates?.let { AdmittedUnitStates(it, boundary) } }
    override val account get() = boundary.read { source.account }
    override val isGuest get() = boundary.read { source.isGuest }
    override val organizations get() = boundary.read { source.organizations }

    override fun chart(org: String): ChartRead = try {
        boundary.read {
            source.chart(org).also {
                if (it is ChartRead.Failed && it.reason == Failure.NOT_ADMITTED)
                    throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { ChartRead.Failed(failure.reason) }
}
