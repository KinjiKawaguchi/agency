package agency.android.client.organization.convergence

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/** A refusal belongs to this org and admission: it is not asked again in this session, and another org's read goes on. */
internal class ConvergenceClient(capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : ConvergenceReads {
    private val allowed = !viewer.isGuest && "convergence" in capabilities
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String): ConvergenceRead = try {
        val id = pathId(org)
        if (!allowed || id !in orgs || id in denied.get()) ConvergenceRead.Denied else answer(id)
    } catch (failure: NodeFailure) { ConvergenceRead.Failed(failure.reason) }

    private fun answer(org: String): ConvergenceRead {
        val response = get("/api/orgs/$org/convergence")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; ConvergenceRead.Denied }
            in 300..399, 401 -> ConvergenceRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> ConvergenceRead.Ready(readConvergence(response.body, org))
            else -> ConvergenceRead.Failed(Failure.REJECTED)
        }
    }
}
