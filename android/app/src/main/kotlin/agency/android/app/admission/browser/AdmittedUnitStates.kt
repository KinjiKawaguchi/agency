package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.state.*

/** A unit read must finish under the same admission and delegate that began it. */
internal class AdmittedUnitStates(private val source: UnitStates,
    private val boundary: OrganizationReadBoundary) : UnitStates {
    override fun agents(org: String, team: String) = guarded { source.agents(org, team) }
    override fun activity(org: String, team: String, since: String) = guarded { source.activity(org, team, since) }

    private fun <T> guarded(read: () -> UnitRead<T>): UnitRead<T> = try {
        boundary.read {
            read().also {
                if (it is UnitRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { UnitRead.Failed(failure.reason) }
}
