package agency.android.app.admission.browser

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.kpis.HeldKpisRead
import agency.android.client.organization.kpis.NewKpi
import agency.android.client.organization.kpis.OrgKpiAdds

/** The owner's new KPIs, under the admission they were offered in. */
internal class AdmittedKpiAdds(private val source: OrgKpiAdds, private val boundary: OrganizationReadBoundary) : OrgKpiAdds {
    override fun held(org: String): HeldKpisRead =
        boundary.admitted({ HeldKpisRead.Failed(it) }, { (it as? HeldKpisRead.Failed)?.reason }) { source.held(org) }

    override fun add(org: String, kpi: NewKpi): OrgChangeWrite = boundary.admittedChange { source.add(org, kpi) }
}
