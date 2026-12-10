package agency.android.client.organization.state

import agency.android.client.inbox.Me
import agency.android.client.node.*
import java.net.URLEncoder
import java.time.Clock
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicReference

/**
 * Refusal is remembered per resource, team and session; transient failures may be read again. A team's view is read once for every page that asks within [SHARED_VIEW_MILLIS]:
 * the answer is kept for that long, per team and session, and each part is taken from it.
 */
internal class UnitStateClient(capabilities: Set<String>, viewer: Me, private val clock: Clock = Clock.systemUTC(),
    private val get: (String) -> NodeResponse) : UnitStates {
    private val teams = viewer.orgs.flatMap { org -> org.teams.map { org.id to it.id } }.toSet()
    private val allowed = !viewer.isGuest
    private val activitySupported = "activity" in capabilities
    private val denied = AtomicReference(emptySet<String>())

    private val shared = ConcurrentHashMap<String, SharedView>()

    override fun view(org: String, team: String): UnitRead<TeamView> =
        read(org, team, "view") { body ->
            TeamView(
                agentsRead = { part { readAgents(body, org, team) } },
                waitingRead = { part { readWaiting(body, org, team) } },
                peopleRead = { viewer -> part { readPersons(body, org, team, viewer) } },
            )
        }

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

    /** What one part of an answer says: its own failure, never another part's. */
    private fun <T> part(parse: () -> T): UnitRead<T> = try { UnitRead.Ready(parse()) } catch (failure: NodeFailure) { UnitRead.Failed(failure.reason) }

    /** A team's view as it was last read, and when. One reader at a time per team: the others wait for its answer and take it. */
    private class SharedView { var body: String? = null; var readAt = 0L }

    private fun <T> answer(path: String, query: String, resource: String, parse: (String) -> T): UnitRead<T> {
        if (resource != "view") return fetch(path, query, resource, parse)
        val entry = shared.computeIfAbsent(path) { SharedView() }
        synchronized(entry) {
            val kept = entry.body
            if (kept != null && clock.millis() - entry.readAt in 0 until SHARED_VIEW_MILLIS) return UnitRead.Ready(parse(kept))
            entry.body = null
            return fetch(path, query, resource) { body -> entry.body = body; entry.readAt = clock.millis(); parse(body) }
        }
    }

    private fun <T> fetch(path: String, query: String, resource: String, parse: (String) -> T): UnitRead<T> {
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

/** How long a read of a team's view serves every page that asks for it: half of the 10 seconds the pages read again after. */
internal const val SHARED_VIEW_MILLIS = 5_000L
