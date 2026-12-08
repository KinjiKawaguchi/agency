package agency.android.client.organization.state

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import kotlinx.serialization.json.*
import java.time.Instant
import java.time.LocalDate

/** Wire timestamps only: an offset or a repaired invalid date is not the node's UTC time. */
fun wireInstant(value: String): Instant? = runCatching {
    require(Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{1,9})?Z").matches(value))
    LocalDate.parse(value.take(10))
    require(value.substring(11, 13).toInt() < 24 && value.substring(17, 19).toInt() < 60)
    Instant.parse(value)
}.getOrNull()

internal fun readAgents(body: String, org: String, team: String): List<AgentState> {
    val raw = decode<JsonObject>(body)
    val view = raw["view"].objectValue()
    requireNode(view.string("org") == org && view.string("team") == team)
    val people = view.array("people").map { it.objectValue() }
    requireNode(people.map { it.string("id") }.distinct().size == people.size)
    // Omitted agentParties means no mapping, not a failed team read.
    val parties = if ("agentParties" in raw) raw.array("agentParties").map { it.objectValue() } else emptyList()
    requireNode(parties.map { it.string("name") }.distinct().size == parties.size)
    requireNode(parties.map { it.string("id") }.distinct().size == parties.size)
    val byName = people.associateBy { it.string("id") }
    return parties.map { party ->
        val name = party.string("name")
        agentState(pathId(party.string("id")), name, byName[name] ?: throw NodeFailure(Failure.INVALID_RESPONSE))
    }
}

/** The state a participant of a team's view has, under the org id the node says the participant is. */
internal fun agentState(id: String, name: String, participant: JsonObject): AgentState {
    val state = participant.string("state").takeIf { it in setOf("working", "idle", "away") } ?: "unknown"
    return AgentState(id, shownLabel(name), state, participant.optionalString("since"), shownLabel(participant.string("status")))
}

internal fun JsonElement?.objectValue(): JsonObject = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
internal fun JsonObject.array(key: String): JsonArray = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
internal fun JsonObject.string(key: String): String {
    val value = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value.isString)
    return value.content
}
internal fun JsonObject.optionalString(key: String): String? = if (key in this) string(key) else null
internal fun JsonObject.bool(key: String): Boolean {
    val value = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!value.isString)
    return value.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
}
