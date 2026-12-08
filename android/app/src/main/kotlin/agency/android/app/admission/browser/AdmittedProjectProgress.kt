package agency.android.app.admission.browser

import agency.android.client.organization.progress.*

/** Completion must belong to the same admission and delegate that dispatched the read, as the tasks read's. */
internal class AdmittedProjectProgress(private val source: ProjectProgressReads, private val boundary: OrganizationReadBoundary) : ProjectProgressReads {
    override fun read(org: String): ProgressRead =
        boundary.admitted({ ProgressRead.Failed(it) }, { (it as? ProgressRead.Failed)?.reason }) { source.read(org) }
}
