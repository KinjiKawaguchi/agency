package agency.android.app.admission.browser

import agency.android.client.organization.plugins.*

/** Completion must belong to the same admission and delegate that dispatched the read, and the read reaches its source with the org it was asked for. */
internal class AdmittedOrgMarks(private val source: OrgMarks, private val boundary: OrganizationReadBoundary) : OrgMarks {
    override fun read(org: String): MarksRead =
        boundary.admitted({ MarksRead.Failed(it) }, { (it as? MarksRead.Failed)?.reason }) { source.read(org) }
}
