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
    override val unitPage get() = boundary.read { source.unitPage?.admitted(boundary) }
    override val members get() = boundary.read { source.members?.let { AdmittedOrgMembers(it, boundary) } }
    override val history get() = boundary.read { source.history?.let { AdmittedOrgHistory(it, boundary) } }
    override val recoveryKeys get() = boundary.read { source.recoveryKeys?.let { AdmittedRecoveryKeys(it, boundary) } }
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
