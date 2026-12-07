package agency.android.client.organization.budget

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/**
 * An owner-only read: the node refuses anyone else (403). A refusal belongs to its org and this admission: it is not asked
 * again in this session, and another org's read goes on. A guest is not asked.
 */
internal class FundingClient(capabilities: Set<String>, viewer: Me, private val get: (String) -> NodeResponse) : FundingReads {
    private val offered = !viewer.isGuest && "orgProgress" in capabilities
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun org(org: String): BudgetRead<BudgetFunding> = guarded {
        val id = pathId(org)
        if (!offered || id !in orgs) BudgetRead.Denied else answer("/api/orgs/$id/progress?days=7") { readBudgetFunding(it) }
    }

    private fun <T> guarded(read: () -> BudgetRead<T>): BudgetRead<T> =
        try { read() } catch (failure: NodeFailure) { BudgetRead.Failed(failure.reason) }

    private fun <T> answer(path: String, reader: (String) -> T): BudgetRead<T> {
        if (path in denied.get()) return BudgetRead.Denied
        val response = get(path)
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + path }; BudgetRead.Denied }
            in 300..399, 401 -> BudgetRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> BudgetRead.Ready(reader(response.body))
            else -> BudgetRead.Failed(Failure.REJECTED)
        }
    }
}
