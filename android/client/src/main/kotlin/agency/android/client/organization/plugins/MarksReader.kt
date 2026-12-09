package agency.android.client.organization.plugins

import agency.android.client.node.*
import kotlinx.serialization.json.*

/** The most attachments an org has: the node refuses more than 100. An answer with more is not an answer, and no part of it is used. */
internal const val MAX_ATTACHMENTS = 100

/**
 * The units the answer says are marked: for the org asked, every (unit, plugin) once, `broken` and `unknown` whole numbers, and `marked` read only as `true`: any other
 * word (a text, a number, `null`) or none is not a mark and is not a failure of the answer.
 */
internal fun readMarks(body: String, org: String): Set<String> {
    val raw = decode<JsonObject>(body)
    requireNode(raw.text("org") == org)
    val attachments = raw.list("attachments").map { it.obj() }
    requireNode(attachments.size <= MAX_ATTACHMENTS)
    val pairs = attachments.map { one ->
        one.text("state")
        one.count("broken")
        one.count("unknown")
        one.text("unit") to one.text("plugin")
    }
    requireNode(pairs.distinct().size == pairs.size)
    return attachments.filter { (it["marked"] as? JsonPrimitive)?.takeIf { flag -> !flag.isString }?.booleanOrNull == true }.map { it.text("unit") }.toSet()
}

private fun JsonElement.obj() = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.list(key: String) = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
private fun JsonObject.text(key: String): String {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}
private fun JsonObject.count(key: String) {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    requireNode((raw.longOrNull ?: -1) in 0..9_007_199_254_740_991L)
}
