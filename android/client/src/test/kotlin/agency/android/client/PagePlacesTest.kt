package agency.android.client

import agency.android.client.inbox.places.MOST_HEADING
import agency.android.client.inbox.places.MOST_OPTION
import agency.android.client.inbox.places.MOST_PLACES
import agency.android.client.inbox.places.Place
import agency.android.client.inbox.places.placedOf
import agency.android.client.inbox.places.placesFrom
import agency.android.client.inbox.places.recommendedOptionOf
import agency.android.client.inbox.places.sentTextOf
import kotlin.random.Random
import org.junit.Assert.*
import org.junit.Test

/** A comment's place line as docs/protocol.md ("Comments") writes and reads it, and the relay's places and recommendation as the app takes them ("Places and the page's recommendation"). */
class PagePlacesTest {
    private val costs = Place("costs", "What it costs")

    @Test fun aCommentAboutAPlaceCarriesItsLineFirstInTheSignedText() {
        assertEquals("[place #costs: What it costs]\nToo high?", sentTextOf("  Too high?\n", costs))
        assertEquals("Too high?", sentTextOf(" Too high? ", null))
    }

    @Test fun aPlaceWithoutWordsSaysNothing() {
        assertEquals("", sentTextOf("  \n ", costs))
    }

    @Test fun aRunOfAnyWhiteSpaceInAHeadingIsOneSpace() {
        val spaces = "\t\n\u000B\u000C\r \u0085\u00A0\u1680\u2000\u200A\u2028\u2029\u202F\u205F\u3000"
        assertEquals("[place #plan: a b]\nWhy?", sentTextOf("Why?", Place("plan", "a${spaces}b")))
    }

    @Test fun theLineHasTheHeadingOnOneLineWithHiddenCharactersMarked() {
        val sent = sentTextOf("Why?", Place("plan", " Two\nlines‮ here "))
        assertEquals("[place #plan: Two lines? here]\nWhy?", sent)
    }

    @Test fun aMessageWithTheLineIsAboutThatPlace() {
        val placed = placedOf("[place #costs: What it costs]\nToo high?\nAnd more.")
        assertEquals(costs, placed.place)
        assertEquals("Too high?\nAnd more.", placed.body)
    }

    @Test fun textsThatOnlyLookLikeALineAreWordsAsTheyAre() {
        val texts = listOf(
            "[place #costs: What it costs]",
            "[place #costs: What it costs] \nwords",
            " [place #costs: What it costs]\nwords",
            "[place #-costs: What it costs]\nwords",
            "[place #costs:  ]\nwords",
            "[place #costs:What it costs]\nwords",
            "[place costs: What it costs]\nwords",
            "[Place #costs: What it costs]\nwords",
            "[place #coésts: What it costs]\nwords",
            "[place #${"a".repeat(101)}: What]\nwords",
            "words\n[place #costs: What it costs]\nmore",
        )
        texts.forEach { text ->
            val placed = placedOf(text)
            assertNull(text, placed.place)
            assertEquals(text, placed.body)
        }
    }

    @Test fun anyPlaceAndAnyWordsReadBackExactlyAsSent() {
        val random = Random(4507)
        repeat(300) {
            val place = Place(generatedId(random), generatedText(random, random.nextInt(1, 60), lines = false).ifBlank { "x" })
            val words = generatedText(random, random.nextInt(1, 200), lines = true).ifBlank { "w" }
            val sent = sentTextOf(words, place)
            val placed = placedOf(sent)
            assertEquals(place.id, placed.place?.id)
            assertEquals(sent.substringAfter('\n'), placed.body)
            assertEquals(sent, "[place #${placed.place?.id}: ${placed.place?.heading}]\n${placed.body}")
        }
    }

    @Test fun theRelaysListIsTakenWhole() {
        assertEquals(listOf(costs, Place("plan", "The plan")), placesFrom("""[{"id":"costs","heading":"What it costs"},{"id":"plan","heading":"The plan"}]"""))
        assertEquals(emptyList<Place>(), placesFrom("[]"))
        assertEquals(listOf(Place("a", "A?B")), placesFrom("""[{"id":"a","heading":" A‮B "}]"""))
    }

    @Test fun aListThatIsWrongInPartIsNotTrustedInPart() {
        val wrong = listOf(
            "", "{}", "null", "not json", """[{"id":"a","heading":"A"}""",
            """[{"id":"a","heading":"A"},{"id":"a","heading":"B"}]""",
            """[{"id":"a","heading":"A","more":1}]""",
            """[{"id":"a"}]""",
            """[{"id":"-a","heading":"A"}]""",
            """[{"id":1,"heading":"A"}]""",
            """[{"id":"a","heading":null}]""",
            """[{"id":"a","heading":"   "}]""",
            """[{"id":"a","heading":"${"h".repeat(MOST_HEADING + 1)}"}]""",
            """[{"id":"a","heading":"A"},"b"]""",
            (0..MOST_PLACES).joinToString(",", "[", "]") { """{"id":"p$it","heading":"P"}""" },
        )
        wrong.forEach { assertNull(it, placesFrom(it)) }
        assertEquals(MOST_PLACES, placesFrom((1..MOST_PLACES).joinToString(",", "[", "]") { """{"id":"p$it","heading":"P"}""" })?.size)
    }

    @Test fun aRecommendationIsOnlyAKeyOfTheRelaysShape() {
        assertEquals("ship", recommendedOptionOf("ship"))
        assertEquals("o".repeat(MOST_OPTION), recommendedOptionOf("o".repeat(MOST_OPTION)))
        listOf("", "o".repeat(MOST_OPTION + 1), "ship\n", "sh‮ip", "a\u0000").forEach { assertNull(it, recommendedOptionOf(it)) }
    }

    private fun generatedId(random: Random): String {
        val first = ('a'..'z') + ('A'..'Z') + ('0'..'9')
        val rest = first + listOf('_', '-')
        return first.random(random) + (0 until random.nextInt(0, 99)).map { rest.random(random) }.joinToString("")
    }

    private fun generatedText(random: Random, length: Int, lines: Boolean): String {
        val alphabet = listOf(0x61, 0x5D, 0x5B, 0x3A, 0x23, 0xE9, 0x65E5, 0x1F600, 0x20) + if (lines) listOf(10) else emptyList()
        return (0 until length).joinToString("") { String(Character.toChars(alphabet[random.nextInt(alphabet.size)])) }.trim()
    }
}
