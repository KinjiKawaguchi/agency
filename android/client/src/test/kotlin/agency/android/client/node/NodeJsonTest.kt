package agency.android.client.node

import java.time.Instant
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** How a member of a node's JSON object is taken, for every reader: a value that is not what it is taken for refuses the answer whole. */
class NodeJsonTest {
    private fun obj(json: String) = Json.parseToJsonElement(json).jsonObject
    private fun refused(block: () -> Any?): Failure? = try { block(); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun anElementIsAnObjectOrTheAnswerIsRefused() {
        assertEquals(obj("""{"a":1}"""), Json.parseToJsonElement("""{"a":1}""").obj())
        for (bad in listOf("[]", "null", "5", "\"x\"")) assertEquals(bad, Failure.INVALID_RESPONSE, refused { Json.parseToJsonElement(bad).obj() })
    }

    @Test fun aMemberIsPresentWhenItIsThereAndNotNull() {
        val o = obj("""{"a":1,"b":null,"c":""}""")
        assertTrue(o.present("a")); assertTrue(o.present("c"))
        assertFalse(o.present("b")); assertFalse(o.present("missing"))
    }

    @Test fun aListIsAListOfAtMostTheBound() {
        val o = obj("""{"a":[1,2,3],"b":{},"c":null}""")
        assertEquals(3, o.list("a", 3).size)
        assertEquals(Failure.INVALID_RESPONSE, refused { o.list("a", 2) })
        for (key in listOf("b", "c", "missing")) assertEquals(key, Failure.INVALID_RESPONSE, refused { o.list(key, 10) })
    }

    @Test fun aTextIsAStringThatIsNotEmpty() {
        val o = obj("""{"a":"x","b":"","c":5,"d":null,"e":true}""")
        assertEquals("x", o.text("a"))
        for (key in listOf("b", "c", "d", "e", "missing")) assertEquals(key, Failure.INVALID_RESPONSE, refused { o.text(key) })
    }

    @Test fun aBooleanIsOneAndNotAStringThatSaysSo() {
        val o = obj("""{"a":true,"b":false,"c":"true","d":null,"e":1,"f":"x"}""")
        assertTrue(o.boolean("a")); assertFalse(o.boolean("b"))
        for (key in listOf("c", "d", "e", "f", "missing")) assertEquals(key, Failure.INVALID_RESPONSE, refused { o.boolean(key) })
    }

    @Test fun aTimeIsInTheWireFormAndIsATime() {
        assertEquals(Instant.parse("2026-12-01T10:00:00Z"), obj("""{"t":"2026-12-01T10:00:00Z"}""").time("t"))
        assertEquals(Instant.parse("2026-12-01T10:00:00.5Z"), obj("""{"t":"2026-12-01T10:00:00.5Z"}""").time("t"))
        for (bad in listOf("yesterday", "2026-12-01", "2026-12-01T10:00:00", "2026-12-01T10:00:00+09:00", "2026-13-45T10:00:00Z", "2026-12-01T10:00:00.1234567890Z", " 2026-12-01T10:00:00Z"))
            assertEquals(bad, Failure.INVALID_RESPONSE, refused { obj("""{"t":"$bad"}""").time("t") })
        assertEquals(Failure.INVALID_RESPONSE, refused { obj("""{"t":5}""").time("t") })
    }

    @Test fun aTextSomeoneElseWroteIsMadePrintableCutByCodePointsAndNotLeftEmpty() {
        assertEquals("A?B", printable("A‮B", 10))
        val emoji = "😀"
        assertEquals(emoji.repeat(5), printable(emoji.repeat(5), 5))
        assertEquals("the cut is of code points, not characters", emoji.repeat(5), printable(emoji.repeat(6), 5))
        assertEquals("x".repeat(3), printable("xxxxx", 3))
        for (blank in listOf("", "   ", "\n\t")) assertEquals(blank, Failure.INVALID_RESPONSE, refused { printable(blank, 5) })
        assertEquals("a hidden-only text is read as its marks", "??", printable("‮‮", 5))
    }

    @Test fun aLabelIsATextMadePrintableAndCut() {
        val o = obj("""{"a":"A‮B","b":"${"x".repeat(300)}","c":"  "}""")
        assertEquals("A?B", o.label("a", 200))
        assertEquals(200, o.label("b", 200).length)
        assertEquals(Failure.INVALID_RESPONSE, refused { o.label("c", 200) })
        assertEquals(Failure.INVALID_RESPONSE, refused { o.label("missing", 200) })
    }
}
