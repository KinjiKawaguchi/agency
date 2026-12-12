package agency.android.client

import agency.android.client.inbox.*
import agency.android.client.text.*
import kotlinx.serialization.json.Json
import org.junit.Assert.*
import org.junit.Test

/** The code a node gives next to the sentence it wrote about a failed read, and that sentence as it is drawn when there is no code the app knows. */
class ReasonCodeTest {
    private val json = Json { ignoreUnknownKeys = true }
    private fun source(code: String?): SnapshotSource = json.decodeFromString(
        """{"kind":"replica","triedAt":"2026-11-24T12:00:00Z"${code?.let { ""","errorCode":"$it"""" } ?: ""}}""",
    )

    @Test fun eachCodeOfTheListIsRead() {
        assertEquals(
            listOf("couldNotReach", "refused", "notServed", "badAnswer", "notAsked"),
            ReasonCode.entries.filter { it != ReasonCode.UNKNOWN }.map { it.wire },
        )
        for (code in ReasonCode.entries.filter { it != ReasonCode.UNKNOWN }) assertEquals(code.wire, code, source(code.wire).reasonCode)
    }

    @Test fun aCodeThatIsNotKnownIsUnknownAndAbsentIsNone() {
        assertEquals(ReasonCode.UNKNOWN, source("timedOut").reasonCode)
        assertEquals(ReasonCode.UNKNOWN, source("unknown").reasonCode)
        assertEquals(ReasonCode.UNKNOWN, source("").reasonCode)
        assertEquals(ReasonCode.UNKNOWN, source("Refused").reasonCode)
        assertNull(source(null).reasonCode)
    }

    @Test fun aSentenceOf200CharactersIsWholeAndOneOf201IsCutWithAnEllipsis() {
        assertEquals(200, PEER_TEXT_MOST)
        assertEquals("a".repeat(200), peerText("a".repeat(200)))
        assertEquals("a".repeat(200) + "…", peerText("a".repeat(201)))
        assertEquals("", peerText(""))
    }

    @Test fun aLetterWithItsAccentIsOneCharacterAndIsNotCutInTheMiddle() {
        val accented = "é"
        assertEquals(accented.repeat(200), peerText(accented.repeat(200)))
        assertEquals(accented.repeat(200) + "…", peerText(accented.repeat(201)))
    }

    @Test fun aSpaceAtTheCutDoesNotStandBeforeTheEllipsis() {
        assertEquals("a".repeat(199) + "…", peerText("a".repeat(199) + " bcd"))
    }

    @Test fun whatHidesOrReordersTextAndALineBreakAreQuestionMarks() {
        assertEquals("no?route?", peerText("no\nroute‮"))
    }
}
