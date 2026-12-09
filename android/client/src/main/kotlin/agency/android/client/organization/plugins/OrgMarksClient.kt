package agency.android.client.organization.plugins

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/**
 * `GET /api/orgs/{org}/plugins` for the owner. A guest and an org of no account are not asked; a 403 or a 404 (not the owner, a node without plugins, an org not in units) says there is
 * nothing to mark, and ends the asks for that org for the session and for no other.
 */
internal class OrgMarksClient(viewer: Me, private val get: (String) -> NodeResponse) : OrgMarks {
    private val allowed = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String): MarksRead = try {
        val id = pathId(org)
        if (!allowed || id !in orgs || id in denied.get()) MarksRead.Denied else answer(id)
    } catch (failure: NodeFailure) { MarksRead.Failed(failure.reason) }

    private fun answer(org: String): MarksRead {
        val response = get("/api/orgs/$org/plugins")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; MarksRead.Denied }
            in 300..399, 401 -> MarksRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> MarksRead.Ready(org, readMarks(response.body, org))
            else -> MarksRead.Failed(Failure.REJECTED)
        }
    }
}
