package agency.android.client.organization.members

import agency.android.client.inbox.Me
import agency.android.client.node.*
import agency.android.client.organization.ChartMemberKind
import agency.android.client.organization.ChartRead
import java.util.concurrent.atomic.AtomicReference

/** The shape of an org written in units, the one whose chart places every agent. */
private const val IN_UNITS = 2L

/** The people with the count of the org's agents from its chart, which is asked only for people that could be read. A chart that cannot be read leaves the count unknown: the people are the answer. */
internal fun withAgents(people: OrgMembersSource, chart: (String) -> ChartRead) = OrgMembersSource { org ->
    when (val read = people.read(org)) {
        is MembersRead.Ready -> MembersRead.Ready(read.people.copy(agents = agentsOf(chart(org))))
        else -> read
    }
}

private fun agentsOf(read: ChartRead): Int? = (read as? ChartRead.Ready)?.chart?.takeIf { it.shape == IN_UNITS }?.members?.count { it.kind == ChartMemberKind.AGENT }

/**
 * `GET /api/orgs/{org}/members` for the owner. A guest and an org of no account are not asked; a 403 or a 404 (not the owner, or an org that is not theirs) leaves that org out, and ends
 * the asks for that org for the session and for no other.
 */
internal class OrgMembersClient(viewer: Me, private val get: (String) -> NodeResponse) : OrgMembersSource {
    private val allowed = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String): MembersRead = try {
        val id = pathId(org)
        if (!allowed || id !in orgs || id in denied.get()) MembersRead.Denied else answer(id)
    } catch (failure: NodeFailure) { MembersRead.Failed(failure.reason) }

    private fun answer(org: String): MembersRead {
        val response = get("/api/orgs/$org/members")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; MembersRead.Denied }
            in 300..399, 401 -> MembersRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> MembersRead.Ready(readPeople(response.body, org))
            else -> MembersRead.Failed(Failure.REJECTED)
        }
    }
}
