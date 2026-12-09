package agency.android.client.organization.history

import agency.android.client.node.*
import agency.android.client.text.shownLabel
import java.time.Instant
import kotlinx.serialization.json.*

/** The most entries a page of the history holds (the page the app asks for); the node's own cap is larger. */
const val HISTORY_PAGE = 50

/** The most changes one version lists; a version with more is refused, not cut. */
internal const val MOST_CHANGES = 200

/** The most code points of a text the node wrote that is kept: the rest is cut. */
internal const val MOST_HISTORY_TEXT = 200

private val WIRE_TIME = Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{1,9})?Z")
private const val MOST_VERSION = 9_007_199_254_740_991L

/**
 * One page of an org's history. Only the fields listed are read (the unit, the agent and the agent's note are not). The versions are consecutive from the one after [after] (1 with none): a jump
 * is a version that vanished silently, so the page is refused. A kept version has a time and a signature word this client knows; one the node does not keep has neither, nor a key, a fork flag, a
 * comparison or changes. A valid signature comes with the key that signed it (or the page is refused), and the key is kept only beside a valid signature. `more` on an empty page is refused. Any other answer is refused whole.
 */
internal fun readHistoryPage(body: String, org: String, after: Long?, limit: Int = HISTORY_PAGE): HistoryPage {
    val raw = decode<JsonObject>(body)
    val list = raw["entries"] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(list.size <= limit)
    val entries = list.mapIndexed { index, element -> entry(element, (after ?: 0L) + 1 + index) }
    val more = raw.flag("more")
    requireNode(!more || entries.isNotEmpty())
    return HistoryPage(org, entries, more)
}

private fun entry(element: JsonElement, expected: Long): HistoryEntry {
    val raw = element as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    val version = raw.number("version")
    requireNode(version == expected)
    val kept = raw.boolean("isKept")
    val changes = (raw["changes"] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)).also { requireNode(it.size <= MOST_CHANGES) }.map { shown(it.string()) }
    if (!kept) {
        listOf("at", "signature", "signedBy", "follows", "comparedWith").forEach { requireNode(!raw.present(it)) }
        requireNode(changes.isEmpty())
        return HistoryEntry(version, false, null, null, null, null, null, emptyList())
    }
    val signature = when (raw.string("signature")) {
        "valid" -> SignatureCheck.VALID; "invalid" -> SignatureCheck.INVALID; "notChecked" -> SignatureCheck.NOT_CHECKED
        else -> throw NodeFailure(Failure.INVALID_RESPONSE)
    }
    val compared = if (raw.present("comparedWith")) raw.number("comparedWith").also { requireNode(it < version) } else null
    // The node gives the key exactly when the signature is valid: a valid version without one is refused, never drawn without saying whose key signed it.
    val signedBy = if (signature == SignatureCheck.VALID) shown(raw.string("signedBy")) else null
    val follows = if (raw.present("follows")) raw.boolean("follows") else null
    return HistoryEntry(version, true, raw.time("at"), signature, signedBy, follows, compared, changes)
}

private fun JsonObject.present(key: String): Boolean = this[key].let { it != null && it !is JsonNull }
private fun JsonElement.string(): String {
    val raw = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}
private fun JsonObject.string(key: String): String = (this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)).string()
private fun JsonObject.number(key: String): Long {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val value = raw.longOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value in 1..MOST_VERSION)
    return value
}
private fun JsonObject.boolean(key: String): Boolean {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    return raw.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
}
/** A flag that is a boolean when it is there and false when it is not (the node leaves `more` out when false). */
private fun JsonObject.flag(key: String): Boolean = if (present(key)) boolean(key) else false
private fun JsonObject.time(key: String): Instant {
    val value = string(key)
    requireNode(value.matches(WIRE_TIME))
    return try { Instant.parse(value) } catch (_: java.time.format.DateTimeParseException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
}
private fun shown(raw: String): String = shownLabel(raw).let { text ->
    val cut = if (text.codePointCount(0, text.length) > MOST_HISTORY_TEXT) text.substring(0, text.offsetByCodePoints(0, MOST_HISTORY_TEXT)) else text
    cut.also { requireNode(it.isNotBlank()) }
}
