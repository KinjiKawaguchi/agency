package agency.android.client.inbox.explanation

import agency.android.client.text.isNodeWhitespace
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject

/** The most characters of a request's page, counting everything in it, and of the words that stand in its place (docs/protocol.md, "Request pages"). */
const val PAGE_HTML_LIMIT = 200_000
const val PAGE_FALLBACK_LIMIT = 2_000

/** A request's page: the author's whole HTML page, and the words that say what it shows wherever it is not drawn. The text of the page is kept as the node gave it. */
data class RequestPage(val html: String, val fallback: String)

/**
 * The `page` of an explanation: `null` when there is none, and when it is not what the node would send (a bound passed, an empty text, a control or hidden character other than the
 * line breaks and tabs a page may hold, or a member that is not an object), so that the rest of the explanation stays, as the node's read of a view leaves a page out.
 */
internal fun readPage(root: JsonObject): RequestPage? = try {
    root["page"]?.takeUnless { it is JsonNull }?.jsonObject?.let { raw ->
        val html = raw.getValue("html").checkedText(PAGE_HTML_LIMIT, lines = true, tabs = true, returns = true)
        val fallback = raw.getValue("fallback").checkedText(PAGE_FALLBACK_LIMIT, lines = true)
        require(listOf(html, fallback).none { it.trim(::isNodeWhitespace).isEmpty() })
        RequestPage(html, fallback)
    }
} catch (_: IllegalArgumentException) { null }
catch (_: NoSuchElementException) { null }

/** The explanation as a node without the capability `requestPages` is read: the page is not read, and every other member stays. */
fun withoutPage(explanation: JsonElement?): JsonElement? =
    if (explanation is JsonObject) JsonObject(explanation - "page") else explanation
