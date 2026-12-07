package agency.android.app.admission.browser

import agency.android.client.node.*
import agency.android.client.organization.progress.*

/** Completion must belong to the same admission and delegate that dispatched the read, as the tasks read's. */
internal class AdmittedProjectProgress(private val source: ProjectProgressReads,
    private val boundary: OrganizationReadBoundary) : ProjectProgressReads {
    override fun read(org: String): ProgressRead = try {
        boundary.read {
            source.read(org).also {
                if (it is ProgressRead.Failed && it.reason == Failure.NOT_ADMITTED) throw NodeFailure(Failure.NOT_ADMITTED)
            }
        }
    } catch (failure: NodeFailure) { ProgressRead.Failed(failure.reason) }
}
