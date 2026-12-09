package agency.android.app.admission.browser

import agency.android.client.organization.plugins.*

/** Completion must belong to the same admission and delegate that dispatched the read. */
internal class AdmittedUnitPluginSpecs(private val source: UnitPluginSpecs, private val boundary: OrganizationReadBoundary) : UnitPluginSpecs {
    override fun read(): SpecsRead =
        boundary.admitted({ SpecsRead.Failed(it) }, { (it as? SpecsRead.Failed)?.reason }) { source.read() }
}
