package agency.android.app.admission.browser

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.targets.*

/** The owner's target changes under the boundary of the admission they were started under. */
internal class AdmittedTargetChanges(private val source: UnitTargetChanges, private val boundary: OrganizationReadBoundary) : UnitTargetChanges {
    override fun read(org: String, unit: String): TargetChangesRead =
        boundary.admitted({ TargetChangesRead.Failed(it) }, { (it as? TargetChangesRead.Failed)?.reason }) { source.read(org, unit) }

    override fun set(org: String, unit: String, kpi: String, value: String, by: String): OrgChangeWrite = boundary.admittedChange { source.set(org, unit, kpi, value, by) }
    override fun clear(org: String, unit: String, kpi: String): OrgChangeWrite = boundary.admittedChange { source.clear(org, unit, kpi) }
}
