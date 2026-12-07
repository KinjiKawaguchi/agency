package agency.android.client.organization.progress

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/** A refusal belongs to this org and admission: it is not asked again in this session, and another org's read goes on. */
internal class ProjectProgressClient(capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : ProjectProgressReads {
    private val allowed = !viewer.isGuest && "projectProgress" in capabilities
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String): ProgressRead = try {
        val id = pathId(org)
        if (!allowed || id !in orgs || id in denied.get()) ProgressRead.Denied else answer(id)
    } catch (failure: NodeFailure) { ProgressRead.Failed(failure.reason) }

    private fun answer(org: String): ProgressRead {
        val response = get("/api/orgs/$org/progress/projects")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; ProgressRead.Denied }
            in 300..399, 401 -> ProgressRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> ProgressRead.Ready(readProjectsProgress(response.body, org))
            else -> ProgressRead.Failed(Failure.REJECTED)
        }
    }
}
