package agency.android.client.organization.outcomes

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/**
 * The numbers are the owner's alone: a guest and an org of no account are not asked, and a 403 or 404 stays this org's answer for the
 * session (it is the same at every read), while another org's read goes on.
 */
internal class OutcomesClient(viewer: Me, private val get: (String) -> NodeResponse) : OutcomesReads {
    private val member = !viewer.isGuest
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun org(org: String, days: Int): OutcomesRead = try {
        val id = pathId(org)
        requireNode(days in 1..90, Failure.INVALID_INPUT)
        if (!member || id !in orgs || id in denied.get()) OutcomesRead.Denied else answer(id, days)
    } catch (failure: NodeFailure) { OutcomesRead.Failed(failure.reason) }

    private fun answer(org: String, days: Int): OutcomesRead {
        val response = get("/api/orgs/$org/outcomes?days=$days")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; OutcomesRead.Denied }
            in 300..399, 401 -> OutcomesRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> {
                val outcomes = readOutcomes(response.body)
                requireNode(outcomes.org == org)
                OutcomesRead.Ready(outcomes)
            }
            else -> OutcomesRead.Failed(Failure.REJECTED)
        }
    }
}
