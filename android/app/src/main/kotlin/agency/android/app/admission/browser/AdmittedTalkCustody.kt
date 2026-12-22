package agency.android.app.admission.browser

import agency.android.client.organization.changes.OrgChangeWrite
import agency.android.client.organization.custody.*

/** The owner's say in who may write to a team's agents, under the boundary of the admission it was started under. */
internal class AdmittedTalkCustody(private val source: TeamTalkCustody, private val boundary: OrganizationReadBoundary) : TeamTalkCustody {
    override fun isOffered(org: String): Boolean = source.isOffered(org)

    override fun read(org: String, team: String): TalkCustodyRead =
        boundary.admitted({ TalkCustodyRead.Failed(it) }, { (it as? TalkCustodyRead.Failed)?.reason }) { source.read(org, team) }

    override fun set(org: String, team: String, letsBrowsers: Boolean): OrgChangeWrite = boundary.admittedChange { source.set(org, team, letsBrowsers) }
}
