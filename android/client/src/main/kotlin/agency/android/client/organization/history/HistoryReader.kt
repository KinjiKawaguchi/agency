package agency.android.client.organization.history

import agency.android.client.node.*
import kotlinx.serialization.json.*

/** The most entries a page of the history holds (the page the app asks for); the node's own cap is larger. */
const val HISTORY_PAGE = 50

/** The most changes one version lists; a version with more is refused, not cut. */
internal const val MOST_CHANGES = 200

/** The most code points of a text the node wrote that is kept: the rest is cut. */
internal const val MOST_HISTORY_TEXT = 200

private const val MOST_VERSION = 9_007_199_254_740_991L

/**
 * One page of an org's history. Only the fields listed are read (the agent's note is not). The versions are consecutive from the one after [after] (1 with none): a jump
 * is a version that vanished silently, so the page is refused. A kept version has a time and a signature word this client knows; one the node does not keep has neither, nor a key, a fork flag, a
 * comparison, changes, unit or agent. A valid signature comes with the line naming the key that signed it (or the page is refused), and that line, the unit and the agent are kept only beside a valid
 * signature; one of the three that the node gives empty, or as anything but text, is refused whatever the signature is, so that no line says whose key signed a version with nothing after it.
 * `more` on an empty page is refused. Any other answer is refused whole.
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
        listOf("at", "signature", "signedBy", "unit", "agent", "follows", "comparedWith").forEach { requireNode(!raw.present(it)) }
        requireNode(changes.isEmpty())
        return HistoryEntry(version, false, null, null, null, null, null, emptyList())
    }
    val signature = when (raw.string("signature")) {
        "valid" -> SignatureCheck.VALID; "invalid" -> SignatureCheck.INVALID; "notChecked" -> SignatureCheck.NOT_CHECKED
        else -> throw NodeFailure(Failure.INVALID_RESPONSE)
    }
    val compared = if (raw.present("comparedWith")) raw.number("comparedWith").also { requireNode(it < version) } else null
    // The node gives the line naming the key exactly when the signature is valid: a valid version without one is refused, never drawn without saying whose key signed it. The line, the unit and the
    // agent are text when given, and one given empty is refused whatever the signature is; they are kept as given only beside a valid signature.
    val isValid = signature == SignatureCheck.VALID
    val signer = given(raw, "signedBy")
    requireNode(!isValid || signer != null)
    val unit = given(raw, "unit")
    val agent = given(raw, "agent")
    val follows = if (raw.present("follows")) raw.boolean("follows") else null
    return HistoryEntry(version, true, raw.time("at"), signature, signer.takeIf { isValid }, follows, compared, changes, unit.takeIf { isValid }, agent.takeIf { isValid })
}

private fun JsonObject.string(key: String): String = text(key)
private fun JsonObject.number(key: String): Long {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    val value = raw.longOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(value in 1..MOST_VERSION)
    return value
}
/** A flag that is a boolean when it is there and false when it is not (the node leaves `more` out when false). */
private fun JsonObject.flag(key: String): Boolean = if (present(key)) boolean(key) else false
private fun shown(raw: String): String = printable(raw, MOST_HISTORY_TEXT)
/** A text the node gave, made printable, or `null` when it gave none; one that is empty, blank once made printable, or not text refuses the page. */
private fun given(raw: JsonObject, key: String): String? = if (raw.present(key)) shown(raw.string(key)) else null
