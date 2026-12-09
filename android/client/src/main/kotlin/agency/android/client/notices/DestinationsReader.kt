package agency.android.client.notices

import agency.android.client.node.*
import kotlinx.serialization.json.*

internal const val MOST_DESTINATIONS = 100
internal const val MOST_LABEL = 200

private val ID = Regex("[A-Za-z0-9_-]{1,128}")

/**
 * The places the node sends notices to: the browsers (`GET /api/push/subscriptions`, `subscriptions`) and the apps (`GET /api/push/tokens`, `tokens`). A node that has no Web Push, or no
 * push to apps, answers 404 for its list: it sends nowhere of that kind, which is an answer, so a list that is [absent] is none. Each entry is read for its id, its label (made printable
 * and cut) and when it registered, and for nothing else: the endpoint, the token, the keys and the device are not read. An entry that cannot be read refuses the whole answer, as does a list
 * of more than [MOST_DESTINATIONS], an id that is not one, or a repeated id within a list.
 */
internal fun readDestinations(subscriptions: String?, tokens: String?): DestinationList =
    DestinationList(read(subscriptions, "subscriptions", DestinationKind.BROWSER) + read(tokens, "tokens", DestinationKind.APP))

private fun read(body: String?, member: String, kind: DestinationKind): List<Destination> {
    if (body == null) return emptyList()
    val list = (decode<JsonObject>(body)[member] as? JsonArray) ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(list.size <= MOST_DESTINATIONS)
    val destinations = list.map { destination(it, kind) }
    requireNode(destinations.map { it.id }.distinct().size == destinations.size)
    return destinations
}

private fun destination(element: JsonElement, kind: DestinationKind): Destination {
    val raw = element as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val id = raw.text("id").also { requireNode(it.matches(ID)) }
    return Destination(kind, id, raw.label("label"), raw.time("registeredAt"))
}

private fun JsonObject.label(key: String): String = label(key, MOST_LABEL)
