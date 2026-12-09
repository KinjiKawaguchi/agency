package agency.android.app.admission.browser

import agency.android.client.organization.state.*

/** A unit read must finish under the same admission and delegate that began it. */
internal class AdmittedUnitStates(private val source: UnitStates, private val boundary: OrganizationReadBoundary) : UnitStates {
    override fun agents(org: String, team: String) = guarded { source.agents(org, team) }
    override fun activity(org: String, team: String, since: String) = guarded { source.activity(org, team, since) }
    override fun people(org: String, team: String, viewer: String?) = guarded { source.people(org, team, viewer) }
    override fun waiting(org: String, team: String) = guarded { source.waiting(org, team) }

    private fun <T> guarded(call: () -> UnitRead<T>): UnitRead<T> =
        boundary.admitted({ UnitRead.Failed(it) }, { (it as? UnitRead.Failed)?.reason }, call)
}
