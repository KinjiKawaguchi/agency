package agency.android.client.organization.outcomes

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/** Owner-only numbers, with terminal refusals scoped to the org and this admitted session. */
internal class OutcomesClient(capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : OutcomeReads {
    private val allowed = !viewer.isGuest && "outcomes" in capabilities
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val refused = AtomicReference(emptySet<String>())
    override fun read(org: String): OutcomesRead = try {
        val id = pathId(org)
        if (!allowed || id !in orgs || id in refused.get()) OutcomesRead.Denied
        else {
            val response = get("/api/orgs/$id/outcomes?days=90")
            when (response.status) {
                403, 404 -> { refused.updateAndGet { it + id }; OutcomesRead.Denied }
                in 300..399, 401 -> OutcomesRead.Failed(Failure.NOT_ADMITTED)
                in 200..299 -> OutcomesRead.Ready(readOutcomes(response.body, id))
                else -> OutcomesRead.Failed(Failure.REJECTED)
            }
        }
    } catch (failure: NodeFailure) { OutcomesRead.Failed(failure.reason) }
}
