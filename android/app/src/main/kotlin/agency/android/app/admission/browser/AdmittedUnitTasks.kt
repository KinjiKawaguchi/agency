package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.tasks.*

/** Completion must belong to the same admission and delegate that dispatched the read. */
internal class AdmittedUnitTasks(private val source: UnitTasks,
    private val boundary: OrganizationReadBoundary) : UnitTasks {
    override fun read(org: String): TasksRead = try {
        boundary.read {
            source.read(org).also {
                if (it is TasksRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { TasksRead.Failed(failure.reason) }
}
