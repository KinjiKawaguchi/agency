package agency.android.app.admission.browser

import agency.android.client.organization.plugins.*

/** Completion must belong to the same admission and delegate that dispatched the read, and the read reaches its source with the org, unit and language it was asked for. */
internal class AdmittedUnitPlugins(private val source: UnitPlugins, private val boundary: OrganizationReadBoundary) : UnitPlugins {
    override fun read(org: String, unit: String, lang: String): PluginsRead =
        boundary.admitted({ PluginsRead.Failed(it) }, { (it as? PluginsRead.Failed)?.reason }) { source.read(org, unit, lang) }
}
