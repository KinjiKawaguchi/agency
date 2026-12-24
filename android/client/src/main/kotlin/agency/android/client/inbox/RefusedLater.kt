package agency.android.client.inbox

import kotlinx.serialization.Serializable

/**
 * A decision the home node took and the team's node refused afterwards, as the node's decision log says (`GET /api/decisions`):
 * `id` is the envelope's id, `message` the team node's words. Nothing is left to do with it on this device; the person decides again.
 */
data class RefusedLater(val id: String, val key: RequestKey, val orgLabel: String, val teamLabel: String,
    val title: String, val decidedAt: String, val message: String)

/** How many decisions of the log are read: the web's recent list reads as many. */
internal const val RECENT_DECISIONS = 20

@Serializable internal data class DecisionLogWire(val entries: List<DecisionLogEntryWire>)

@Serializable internal data class DecisionLogEntryWire(val id: String, val org: String, val team: String, val kind: String, val target: String,
    val choice: String? = null,
    val title: String? = null, val decidedAt: String, val state: DecisionStateWire)

/** The kind and a refusal's message: `applied` and `delivered` ask nothing of the app, and `queued` keeps its request off the list ([QueuedSend]). */
@Serializable internal data class DecisionStateWire(val kind: String, val message: String? = null)

/** The refused decisions of the log that belong to a team of `me`, newest first as the node listed them. */
internal fun refusedLater(log: DecisionLogWire, me: Me): List<RefusedLater> = log.entries.mapNotNull { entry ->
    val message = entry.state.message?.takeIf { entry.state.kind == "refused" } ?: return@mapNotNull null
    val org = me.orgs.firstOrNull { it.id == entry.org } ?: return@mapNotNull null
    val team = org.teams.firstOrNull { it.id == entry.team } ?: return@mapNotNull null
    RefusedLater(entry.id, RequestKey(org.id, team.id, entry.target), org.label, team.label,
        entry.title ?: entry.target, entry.decidedAt, message)
}
