package agency.android.app.admission.browser

import agency.android.client.organization.history.*

/** Completion must belong to the same admission and delegate that dispatched the read, and the read reaches its source with the org and the page it was asked for. */
internal class AdmittedOrgHistory(private val source: OrgHistorySource, private val boundary: OrganizationReadBoundary) : OrgHistorySource {
    override fun read(org: String, after: Long?): HistoryRead =
        boundary.admitted({ HistoryRead.Failed(it) }, { (it as? HistoryRead.Failed)?.reason }) { source.read(org, after) }
}
