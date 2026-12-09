package agency.android.client.node

import agency.android.client.text.shownLabel
import java.time.Instant
import kotlinx.serialization.json.*

/** The form of a time on the wire: `YYYY-MM-DDTHH:MM:SS`, with a fraction of at most nine digits, and `Z`. */
internal val WIRE_TIME = Regex("[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(\\.[0-9]{1,9})?Z")

// What the readers of a node's answers have in common: how a member of a JSON object is taken. Each reader keeps what it decides itself (an id's form, a bound, what a missing member means); a value that
// is not what it is taken for refuses the answer whole (`INVALID_RESPONSE`).

internal fun JsonElement.obj(): JsonObject = this as? JsonObject ?: throw NodeFailure(Failure.INVALID_RESPONSE)

/** Whether the member is there and is not `null`. */
internal fun JsonObject.present(key: String): Boolean = this[key].let { it != null && it !is JsonNull }

/** A member that is a list of at most `most` items. */
internal fun JsonObject.list(key: String, most: Int): JsonArray {
    val list = this[key] as? JsonArray ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(list.size <= most)
    return list
}

/** A text that is a string and is not empty. */
internal fun JsonElement.string(): String {
    val raw = this as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(raw.isString && raw.content.isNotEmpty())
    return raw.content
}

internal fun JsonObject.text(key: String): String = (this[key] ?: throw NodeFailure(Failure.INVALID_RESPONSE)).string()

/** A member that is an id ([ID_FORM]). */
internal fun JsonObject.id(key: String): String = nodeId(text(key))

/** A boolean that is one: not a string that says so, and not `null`. */
internal fun JsonObject.boolean(key: String): Boolean {
    val raw = this[key] as? JsonPrimitive ?: throw NodeFailure(Failure.INVALID_RESPONSE)
    requireNode(!raw.isString)
    return raw.booleanOrNull ?: throw NodeFailure(Failure.INVALID_RESPONSE)
}

/** A time in the wire form that is a time. */
internal fun JsonObject.time(key: String): Instant {
    val value = text(key)
    requireNode(value.matches(WIRE_TIME))
    return try { Instant.parse(value) } catch (_: java.time.format.DateTimeParseException) { throw NodeFailure(Failure.INVALID_RESPONSE) }
}

/** A text someone else wrote, made printable and cut to `most` code points; what is left of it is not empty. */
internal fun printable(raw: String, most: Int): String = shownLabel(raw).let { text ->
    val cut = if (text.codePointCount(0, text.length) > most) text.substring(0, text.offsetByCodePoints(0, most)) else text
    cut.also { requireNode(it.isNotBlank()) }
}

internal fun JsonObject.label(key: String, most: Int): String = printable(text(key), most)
