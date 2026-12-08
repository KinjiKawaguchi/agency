package agency.android.app.admission.browser

import agency.android.client.organization.tasks.*

/** Completion must belong to the same admission and delegate that dispatched the read. */
internal class AdmittedUnitTasks(private val source: UnitTasks, private val boundary: OrganizationReadBoundary) : UnitTasks {
    override fun read(org: String): TasksRead =
        boundary.admitted({ TasksRead.Failed(it) }, { (it as? TasksRead.Failed)?.reason }) { source.read(org) }
}
