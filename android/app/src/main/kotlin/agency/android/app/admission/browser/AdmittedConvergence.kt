package agency.android.app.admission.browser

import agency.android.client.organization.convergence.*

/** Completion must belong to the same admission and delegate that dispatched the read, and the read reaches its source with the org it was asked for. */
internal class AdmittedConvergence(private val source: ConvergenceReads, private val boundary: OrganizationReadBoundary) : ConvergenceReads {
    override fun read(org: String): ConvergenceRead =
        boundary.admitted({ ConvergenceRead.Failed(it) }, { (it as? ConvergenceRead.Failed)?.reason }) { source.read(org) }
}
