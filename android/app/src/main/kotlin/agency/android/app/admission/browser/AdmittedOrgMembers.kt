package agency.android.app.admission.browser

import agency.android.client.organization.members.*

/** Completion must belong to the same admission and delegate that dispatched the read, and the read reaches its source with the org it was asked for. */
internal class AdmittedOrgMembers(private val source: OrgMembersSource, private val boundary: OrganizationReadBoundary) : OrgMembersSource {
    override fun read(org: String): MembersRead =
        boundary.admitted({ MembersRead.Failed(it) }, { (it as? MembersRead.Failed)?.reason }) { source.read(org) }
}
