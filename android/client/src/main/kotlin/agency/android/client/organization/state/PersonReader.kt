package agency.android.client.organization.state

import agency.android.client.node.*
import kotlinx.serialization.json.*

/**
 * What a team's view says of the people of the org, by the node's join of a participant to an org person (`personParties`: the participant's name and the org person's id).
 * A participant is a person only through that join, by exact equality of the name: a label or a lookalike name is never matched, so a participant called `bob` is not the person `bob`.
 * `personParties` and `viewer` are the node's word for a team it owns (from its own configuration and definition) and the team node's word for a team on another node, which the home
 * node filters to persons the definition places in the team's unit but not for `viewer`: what is drawn is what the team's node says, not a fact the home node checked.
 *
 * The one exception is the viewer: the team addresses them by a name of its own (`viewer` of the answer), and that participant is the person `viewerPerson` when no entry
 * names that participant and none names the viewer's person by another participant. An answer with no `viewer` (or an empty one) has no exception, and neither does a
 * read made with no viewer person.
 */
internal fun readPersons(body: String, org: String, team: String, viewerPerson: String?): List<AgentState> {
    val raw = decode<JsonObject>(body)
    val view = raw["view"].objectValue()
    requireNode(view.string("org") == org && view.string("team") == team)
    val participants = view.array("people").map { it.objectValue() }
    requireNode(participants.map { it.string("id") }.distinct().size == participants.size)
    // Omitted personParties means no mapping, not a failed team read.
    val parties = if ("personParties" in raw) raw.array("personParties").map { it.objectValue() } else emptyList()
    requireNode(parties.map { it.string("name") }.distinct().size == parties.size)
    requireNode(parties.map { it.string("id") }.distinct().size == parties.size)
    val byName = participants.associateBy { it.string("id") }
    val named = parties.map { party ->
        val name = party.string("name")
        agentState(pathId(party.string("id")), name, byName[name] ?: throw NodeFailure(Failure.INVALID_RESPONSE))
    }
    val addressed = raw.optionalString("viewer")?.takeIf { it.isNotEmpty() }
    val isViewerNamed = parties.any { it.string("name") == addressed } || (viewerPerson != null && parties.any { it.string("id") == viewerPerson })
    val own = if (viewerPerson == null || addressed == null || isViewerNamed) null
        else byName[addressed]?.let { agentState(pathId(viewerPerson), addressed, it) }
    return named + listOfNotNull(own)
}
