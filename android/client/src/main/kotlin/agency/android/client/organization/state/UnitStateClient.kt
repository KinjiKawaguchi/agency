package agency.android.client.organization.state

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.net.URLEncoder
import java.util.concurrent.atomic.AtomicReference

/** Refusal is remembered per resource, team and session; transient failures may be read again. */
internal class UnitStateClient(capabilities: Set<String>, viewer: Me,
    private val get: (String) -> NodeResponse) : UnitStates {
    private val teams = viewer.orgs.flatMap { org -> org.teams.map { org.id to it.id } }.toSet()
    private val allowed = !viewer.isGuest
    private val activitySupported = "activity" in capabilities
    private val denied = AtomicReference(emptySet<String>())

    override fun agents(org: String, team: String): UnitRead<List<AgentState>> =
        read(org, team, "view") { readAgents(it, org, team) }

    override fun people(org: String, team: String, viewer: String?): UnitRead<List<AgentState>> =
        read(org, team, "view") { readPersons(it, org, team, viewer) }

    override fun waiting(org: String, team: String): UnitRead<Int> =
        read(org, team, "view") { readWaiting(it, org, team) }

    override fun activity(org: String, team: String, since: String): UnitRead<ActivityPage> = try {
        requireNode(wireInstant(since) != null, Failure.INVALID_INPUT)
        read(org, team, "activity", "?since=${URLEncoder.encode(since, Charsets.UTF_8)}") {
            readActivity(it, org, team, since)
        }
    } catch (failure: NodeFailure) { UnitRead.Failed(failure.reason) }

    private fun <T> read(org: String, team: String, resource: String, query: String = "",
        parse: (String) -> T): UnitRead<T> = try {
        val path = "/api/orgs/${pathId(org)}/teams/${pathId(team)}/$resource"
        when {
            !allowed || (org to team) !in teams || path in denied.get() -> UnitRead.Denied
            resource == "activity" && !activitySupported -> UnitRead.Unavailable
            else -> answer(path, query, resource, parse)
        }
    } catch (failure: NodeFailure) { UnitRead.Failed(failure.reason) }

    private fun <T> answer(path: String, query: String, resource: String, parse: (String) -> T): UnitRead<T> {
        val response = get(path + query)
        return when (response.status) {
            403 -> { denied.updateAndGet { it + path }; UnitRead.Denied }
            404 -> if (resource == "activity") UnitRead.Unavailable
                else { denied.updateAndGet { it + path }; UnitRead.Denied }
            in 300..399, 401 -> UnitRead.Failed(Failure.NOT_ADMITTED)
            in 200..299 -> UnitRead.Ready(parse(response.body))
            else -> UnitRead.Failed(Failure.REJECTED)
        }
    }
}
