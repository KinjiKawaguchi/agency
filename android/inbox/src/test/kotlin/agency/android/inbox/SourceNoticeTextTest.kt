package agency.android.inbox

import agency.android.client.inbox.*
import agency.android.client.text.*
import org.junit.Assert.*
import org.junit.Test

/**
 * What a team's notice says of a copy that could not be renewed: a code the app knows is said in the app's own words and none of the node's text is drawn; with no code, or a code the
 * app does not know, the node's text is drawn, on one line and cut short (docs/glossary.md, "Reason code").
 */
class SourceNoticeTextTest {
    private val known = listOf("couldNotReach", "refused", "notServed", "badAnswer", "notAsked")
    private val tried = "2026-11-24T12:01:00Z"
    private val read = "a week ago"

    private fun source(fetchedAt: String? = "2026-11-24T12:00:00Z", error: String? = null, code: String? = null) =
        SnapshotSource("replica", fetchedAt, tried, error, code)

    @Test fun eachCodeIsSaidInTheAppsWordsAndTheNodesTextIsNotDrawn() {
        for (language in listOf("en", "ja")) {
            val words = InboxWords.forLanguage(language)
            for (code in known) {
                val cause = words.text("reasonCode.$code")
                val withText = source(error = "the node wrote this", code = code)
                assertEquals(code, words.text("replica.staleCopyFor", "when" to read, "cause" to cause), sourceNoticeText(withText, words, read))
                assertEquals(code, words.text("replica.neverReadFor", "cause" to cause), sourceNoticeText(withText, words, null))
                assertFalse(code, sourceNoticeText(withText, words, read).contains("the node wrote this"))
                assertEquals("a code with no text is said the same", sourceNoticeText(withText, words, read), sourceNoticeText(source(code = code), words, read))
            }
        }
    }

    @Test fun theFiveCodesHaveFiveDifferentSentencesInBothLanguages() {
        for (language in listOf("en", "ja")) {
            val words = InboxWords.forLanguage(language)
            assertEquals(6, (known + "unknown").map { words.text("reasonCode.$it") }.toSet().size)
        }
        assertEquals("このノードは、チームのノードから答えを得られませんでした。", InboxWords.forLanguage("ja").text("reasonCode.couldNotReach"))
        assertEquals("The team’s node answered with an error.", InboxWords.forLanguage("en").text("reasonCode.refused"))
    }

    @Test fun withNoCodeTheNodesTextIsDrawnAsItAlwaysWas() {
        val words = InboxWords.forLanguage("en")
        assertEquals(words.text("replica.staleCopy", "when" to read, "reason" to "no route"), sourceNoticeText(source(error = "no route"), words, read))
        assertEquals(words.text("replica.neverRead", "reason" to "no route"), sourceNoticeText(source(fetchedAt = null, error = "no route"), words, null))
    }

    @Test fun aCodeThatIsNotKnownDrawsTheNodesTextAndWithNoTextSaysTheReasonIsNotKnown() {
        val words = InboxWords.forLanguage("en")
        assertEquals(
            words.text("replica.staleCopy", "when" to read, "reason" to "newer words"),
            sourceNoticeText(source(error = "newer words", code = "somethingNew"), words, read),
        )
        assertEquals(
            words.text("replica.neverRead", "reason" to "newer words"),
            sourceNoticeText(source(fetchedAt = null, error = "newer words", code = "unknown"), words, null),
        )
        assertEquals(
            words.text("replica.staleCopyFor", "when" to read, "cause" to "The reason is not known."),
            sourceNoticeText(source(code = "somethingNew"), words, read),
        )
        assertEquals("This team has not been read yet. The reason is not known.", sourceNoticeText(source(fetchedAt = null, code = "unknown"), words, null))
    }

    @Test fun theNodesTextIsOneLineCutAt200Characters() {
        val words = InboxWords.forLanguage("en")
        val long = "x".repeat(250)
        val shown = sourceNoticeText(source(error = long), words, read)
        assertEquals(words.text("replica.staleCopy", "when" to read, "reason" to "x".repeat(200) + "…"), shown)
        assertFalse(shown.contains(long))
    }

    @Test fun aSourceOfAKindANewerNodeWritesWithNothingToNameSaysTheReadFailed() {
        val words = InboxWords.forLanguage("en")
        assertEquals(words.text("failed.title"), sourceNoticeText(SnapshotSource("newer"), words, null))
    }
}
