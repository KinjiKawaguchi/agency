package agency.android.client.organization.history

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/**
 * `GET /api/orgs/{org}/history` for the owner, a page at a time. A guest and an org of no account are not asked; a 403 or a 404 leaves that org out, and ends the asks for it for the session and for
 * no other. The page asked for is a whole number after the version before it, never text.
 */
internal class OrgHistoryClient(viewer: Me, private val get: (String) -> NodeResponse) : OrgHistorySource {
    private val allowed = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String, after: Long?): HistoryRead = try {
        val id = pathId(org)
        requireNode(after == null || after in 1..9_007_199_254_740_991L, Failure.INVALID_INPUT)
        if (!allowed || id !in orgs || id in denied.get()) HistoryRead.Denied else answer(id, after)
    } catch (failure: NodeFailure) { HistoryRead.Failed(failure.reason) }

    private fun answer(org: String, after: Long?): HistoryRead {
        val response = get("/api/orgs/$org/history?limit=$HISTORY_PAGE${after?.let { "&after=$it" }.orEmpty()}")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; HistoryRead.Denied }
            in 300..399, 401 -> HistoryRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> HistoryRead.Ready(readHistoryPage(response.body, org, after))
            else -> HistoryRead.Failed(Failure.REJECTED)
        }
    }
}
