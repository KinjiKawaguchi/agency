package agency.android.organization.goal

import agency.android.organization.OrganizationWords
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/**
 * What a duration written as the card writes it reads as: `testdata/duration-texts.json` is the table every client's reader reads (the web's tests read it too), so that the
 * readers cannot drift. It was made by a reader of its own (decimal arithmetic), not by either client's.
 */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35])
class DurationTextTest {
    private val table = Json.parseToJsonElement(File(System.getProperty("agency.fixtures"), "duration-texts.json").readText()).jsonObject
    private val words = mapOf("en" to OrganizationWords.forLanguage("en"), "ja" to OrganizationWords.forLanguage("ja"))

    private fun cases(key: String): List<JsonObject> = (table.getValue(key) as JsonArray).map { it.jsonObject }

    @Test fun theTableHasItsUnitWordsTheSameAsTheCatalogs() {
        for ((language, unitWords) in table.getValue("units").jsonObject) {
            for ((unit, word) in unitWords.jsonObject) assertEquals("$language $unit", word.jsonPrimitive.content, words.getValue(language).text("duration.$unit"))
        }
    }

    @Test fun everyTextOfTheTableReadsAsItsSeconds() {
        val reads = cases("reads")
        assertTrue(reads.size > 50)
        for (case in reads) {
            val language = case.getValue("units").jsonPrimitive.content
            val text = case.getValue("text").jsonPrimitive.content
            assertEquals("($language) ${text.map { it.code }}", case.getValue("seconds").jsonPrimitive.content, durationSeconds(text, words.getValue(language)))
        }
    }

    @Test fun everyRefusedTextOfTheTableReadsAsNone() {
        val refuses = cases("refuses")
        assertTrue(refuses.size > 50)
        for (case in refuses) {
            val language = case.getValue("units").jsonPrimitive.content
            val text = case.getValue("text").jsonPrimitive.content
            assertNull("($language) ${text.map { it.code }}", durationSeconds(text, words.getValue(language)))
        }
    }

    @Test fun theTableHasACaseForEachLanguageAndNoReadTwice() {
        for (key in listOf("reads", "refuses")) assertEquals(setOf("en", "ja"), cases(key).map { it.getValue("units").jsonPrimitive.content }.toSet())
        val keys = cases("reads").map { it.getValue("units").jsonPrimitive.content + "/" + it.getValue("text").jsonPrimitive.content }
        assertEquals(keys.size, keys.toSet().size)
    }

    // The card rounds what it writes (47.5 hours is `48h`), so the text it writes may be another span than the one it wrote, and then the card writes that span in another unit
    // (`48h` is 2 days, `2d`). The span read from the card's text is one that the card writes back as a text that reads as the same span.
    @Test fun aSpanTheCardWritesReadsAsASpanThatTheCardWritesBackAsTheSame() {
        for (language in listOf("en", "ja")) {
            val format = GoalFormat(if (language == "en") java.util.Locale.US else java.util.Locale.JAPAN, words.getValue(language))
            for (seconds in (0L..400L * 86_400L step 1_777L)) {
                val text = format.value(response, seconds.toString())
                val read = durationSeconds(text, words.getValue(language))
                assertNotNull("$language $text", read)
                assertEquals("$language $text", read, durationSeconds(format.value(response, read!!), words.getValue(language)))
            }
        }
    }
}
