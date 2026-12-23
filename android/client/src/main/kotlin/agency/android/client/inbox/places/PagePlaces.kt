package agency.android.client.inbox.places

import agency.android.client.text.shownLabel
import agency.android.client.text.trimNodeWhitespace
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.contentOrNull

// The places of a request's page and what the page recommends (docs/protocol.md, "Places and the page's recommendation"; docs/glossary.md, "Place", "Page's recommendation"), and a comment
// about a place, which carries the place in its own words ("Comments"): its first line is `[place #<id>: <heading>]`, and the comment follows on the next line. The line is part of the text the
// owner's device signs; nothing else of the place travels. Everything the relay says comes from the author's page, so it is read as untrusted text.

/** A place of the page: the id of its element and the words of its heading. */
data class Place(val id: String, val heading: String)

/** The form of a place's id: the relay lists no other, and a comment's line names no other. */
val PLACE_ID = Regex("[A-Za-z0-9][A-Za-z0-9_-]{0,99}")

/** The most places one page has, and the longest heading and option key the relay says. */
const val MOST_PLACES = 50
const val MOST_HEADING = 200
const val MOST_OPTION = 200

private val LINE = Regex("^\\[place #([^\\s:\\]]+): ([^\\n]*)\\]\\n")
/** A run of Unicode's white space, written out: the JVM's `\s` takes ASCII only without its flag `U`, which Android's patterns do not have. */
private val RUNS_OF_SPACE = Regex("[\\u0009-\\u000D\\u0085\\p{Z}]+")

/** The line that names a place: its heading on one line, as it was shown. */
fun placeLine(place: Place): String = "[place #${place.id}: ${shownLabel(place.heading.replace(RUNS_OF_SPACE, " ").trim())}]"

/** What is sent and signed for [text] about [place]: no words are no words (a place alone says nothing), and words about a place carry its line first. Both are trimmed as every sent text is. */
fun sentTextOf(text: String, place: Place?): String {
    val words = trimNodeWhitespace(text)
    return if (words.isEmpty() || place == null) words else "${placeLine(place)}\n$words"
}

/** A message of a thread read for its place: the place its first line names, and the rest. */
data class Placed(val place: Place?, val body: String)

/** A text with no such line, or a line whose id is not of the place form or whose heading is empty, is the text as it is. */
fun placedOf(text: String): Placed {
    val line = LINE.find(text) ?: return Placed(null, text)
    val id = line.groupValues[1]
    val heading = line.groupValues[2].trim()
    if (heading.isEmpty() || !PLACE_ID.matches(id)) return Placed(null, text)
    return Placed(Place(id, heading), text.substring(line.value.length))
}

private val json = Json { isLenient = false }

private fun lengthOf(text: String): Int = text.codePointCount(0, text.length)

private fun placeOf(value: Any?): Place? {
    if (value !is JsonObject || value.size != 2) return null
    val id = (value["id"] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull ?: return null
    val heading = (value["heading"] as? JsonPrimitive)?.takeIf { it.isString }?.contentOrNull ?: return null
    if (!PLACE_ID.matches(id)) return null
    val words = shownLabel(heading).trim()
    return if (words.isEmpty() || lengthOf(words) > MOST_HEADING) null else Place(id, words)
}

/** The places in the relay's list, or none when the list is not one the relay makes (too many, an entry of another shape, an id twice): a list that is wrong in part is not trusted in part. */
fun placesFrom(text: String): List<Place>? {
    val value = try {
        json.parseToJsonElement(text)
    } catch (_: IllegalArgumentException) {
        return null
    }
    if (value !is JsonArray || value.size > MOST_PLACES) return null
    val places = value.map(::placeOf)
    if (places.any { it == null }) return null
    val kept = places.filterNotNull()
    return if (kept.map(Place::id).toSet().size == kept.size) kept else null
}

/** The option a page says it recommends, or none for a text the relay never says: empty, too long, or with a hidden character. Whether it is an option of the request is the screen's check. */
fun recommendedOptionOf(text: String): String? =
    if (text.isEmpty() || lengthOf(text) > MOST_OPTION || shownLabel(text) != text) null else text
