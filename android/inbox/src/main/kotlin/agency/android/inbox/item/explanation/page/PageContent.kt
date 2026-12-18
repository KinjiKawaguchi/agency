package agency.android.inbox.item.explanation.page

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/** A library the page names, as the home node gave it: its address as the page wrote it, whether it is a script or a style, and its text. */
internal data class PageLibrary(val url: String, val kind: String, val text: String)

/** What the relay is given to draw: the page, the words that stand where it is not drawn, and the libraries. */
internal data class PageContent(val html: String, val fallback: String, val libraries: List<PageLibrary>)

/** The one message that gives the relay its page, with its scripts on: the text the relay parses. */
internal fun pageMessage(content: PageContent): String = buildJsonObject {
    put("kind", "page")
    put("html", content.html)
    put("fallback", content.fallback)
    put("scripts", true)
    put("libraries", JsonArray(content.libraries.map { library ->
        JsonObject(mapOf("url" to JsonPrimitive(library.url), "kind" to JsonPrimitive(library.kind), "text" to JsonPrimitive(library.text)))
    }))
}.toString()

/** The script that gives the relay a message: the text is a literal, never code, and it is posted from this window, which is the only source the relay takes. */
internal fun postToRelayScript(message: String): String = "window.postMessage(${scriptLiteral(message)}, '*')"
