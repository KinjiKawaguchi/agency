package agency.android.client.notices

import agency.android.client.node.*
import kotlinx.serialization.json.*

private const val MOST_TEAM_NODES = 500
private val NODE_FORM = Regex("[0-9a-f]{16}")

/**
 * A node of the owner's teams that did not answer for 24 hours: silent now, or answering again ([isBack]). `org`, `node` and `since` name the silence in both states; `node` is a digest
 * and no address. `team` is the first of the [teams] that wait on the node, with the label the org's definition gives it.
 */
data class TeamNodeNotice(
    val org: String, val node: String, val since: String, val isBack: Boolean, val team: String, val label: String, val teams: Long,
)

/**
 * `teamNodeNotices` of the owner's `/api/me` (`docs/protocol.md`): the one sign that the node offers it. Null when the node does not give it, or gives a list this client cannot read whole:
 * then nothing is known of any node, which is never an empty list.
 */
internal fun readTeamNodeNotices(me: JsonObject): List<TeamNodeNotice>? {
    if (me["teamNodeNotices"] !is JsonArray) return null
    return try { me.list("teamNodeNotices", MOST_TEAM_NODES).map { notice(it.obj()) } } catch (_: NodeFailure) { null }
}

private fun notice(raw: JsonObject): TeamNodeNotice {
    raw.time("since")
    val teams = (raw["teams"] as? JsonPrimitive)?.takeIf { !it.isString }?.longOrNull
    requireNode(teams != null && teams > 0)
    return TeamNodeNotice(
        org = raw.id("org"), node = raw.text("node").also { requireNode(it.matches(NODE_FORM)) }, since = raw.text("since"),
        isBack = when (raw.text("state")) { "gone" -> false; "back" -> true; else -> throw NodeFailure(Failure.INVALID_RESPONSE) },
        team = raw.id("team"), label = raw.label("label", MOST_LABEL), teams = checkNotNull(teams),
    )
}
