package agency.android.client.organization.tasks

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.util.concurrent.atomic.AtomicReference

/** A denial belongs to this org and admission; it must not suppress another org's tab. */
internal class UnitTasksClient(capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : UnitTasks {
    private val allowed = !viewer.isGuest && "tickets" in capabilities
    private val orgs = viewer.orgs.map { it.id }.toSet()
    private val denied = AtomicReference(emptySet<String>())

    override fun read(org: String): TasksRead = try {
        val id = pathId(org)
        if (!allowed || id !in orgs || id in denied.get()) TasksRead.Denied
        else answer(id)
    } catch (failure: NodeFailure) { TasksRead.Failed(failure.reason) }

    private fun answer(org: String): TasksRead {
        val response = get("/api/orgs/$org/tickets")
        return when (response.status) {
            403, 404 -> { denied.updateAndGet { it + org }; TasksRead.Denied }
            in 300..399, 401 -> TasksRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> TasksRead.Ready(readTasks(response.body, org))
            else -> TasksRead.Failed(Failure.REJECTED)
        }
    }
}
