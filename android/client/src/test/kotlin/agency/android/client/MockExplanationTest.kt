package agency.android.client

import agency.android.client.inbox.explanation.*
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class MockExplanationTest {
    @Test fun sharedMockRequestRetainsBothPagesAndTheAuthorsCaution() {
        val sample = Json.parseToJsonElement(File(System.getProperty("agency.fixtures"),
            "../request-mock.sample.json").readText()).jsonObject
        val raw = sample.getValue("explanation").jsonObject
        val explanation = readExplanation(raw, sample.getValue("context").jsonPrimitive.content)!!
        assertEquals(3, explanation.parts.size)
        val mocks = explanation.parts.filterIsInstance<Part.Mock>()
        assertEquals(listOf("Layout A: email first", "Layout B: passkey first"), mocks.map { it.title })
        mocks.forEachIndexed { index, mock ->
            val part = raw.getValue("parts").jsonArray[index].jsonObject
            assertEquals(part.getValue("html").jsonPrimitive.content, mock.html)
            assertEquals(part.getValue("fallback").jsonPrimitive.content, mock.fallback)
        }
        assertEquals(Part.Caution("The mocks show the layout only: the colors are not the app's."),
            explanation.parts.last())
    }

    private fun mock(title: String = "A layout", html: String = "<h1>Example</h1>", fallback: String = "A heading.") =
        buildJsonObject { put("type", "mock"); put("title", title); put("html", html); put("fallback", fallback) }
    private fun document(parts: List<JsonElement>) = buildJsonObject {
        put("summary", "Choose a layout")
        put("background", buildJsonObject { put("about", ""); put("whyNow", ""); put("ifNobodyDecides", "") })
        put("parts", JsonArray(parts))
    }
    private fun read(vararg parts: JsonElement): Explanation? = readExplanation(document(parts.toList()), "Choose a layout")

    @Test fun mockRetainsAuthorBytesAndSearchesOnlyItsTitleAndFallback() {
        val html = "<!doctype html>\n<html>\t<h1>hiddenmarkup</h1></html>"
        val part = Part.Mock("A layout", html, "Two lines.\nA second line.")
        val explanation = read(mock(part.title, html, part.fallback))!!
        assertEquals(listOf(part), explanation.parts)
        assertTrue(explanation.searchTexts().containsAll(listOf(part.title, part.fallback)))
        assertFalse(explanation.searchTexts().any { it.contains("hiddenmarkup") })
        assertEquals(listOf(listOf(part)), explanation.partRows(true))
    }

    @Test fun limitsCountUnicodeScalarsAndKeepTheWholeExplanationLimit() {
        for (unit in listOf("x", "\uD83D\uDE00")) {
            assertNotNull(read(mock(title = unit.repeat(100))))
            assertNull(read(mock(title = unit.repeat(101))))
            assertNotNull(read(mock(html = unit.repeat(60_000))))
            assertNull(read(mock(html = unit.repeat(60_001))))
            assertNotNull(read(mock(fallback = unit.repeat(1000))))
            assertNull(read(mock(fallback = unit.repeat(1001))))
            assertNotNull(read(mock(html = unit.repeat(60_000)), mock(html = unit.repeat(60_000))))
            assertNull(read(mock(), mock(), mock()))
        }
        // Escaped HTML is also outside the whole limit.
        assertNotNull(read(mock(html = "\"".repeat(60_000))))
        val text = buildJsonObject { put("type", "text"); put("text", "x".repeat(2000)) }
        assertNull(read(mock(), *Array(15) { text }))
    }

    @Test fun theWholeStillCountsMockTitlesAndFallbacksAtItsExactBoundary() {
        fun text(value: String) = buildJsonObject { put("type", "text"); put("text", value) }
        val fixed = listOf(mock("t".repeat(100), "x".repeat(60_000), "f".repeat(1000))) +
            List(14) { text("x".repeat(2000)) }
        val counted = listOf(mock("t".repeat(100), "", "f".repeat(1000))) + fixed.drop(1) + text("")
        val encoded = document(counted).toString()
        val room = 30_000 - encoded.codePointCount(0, encoded.length)
        assertTrue(room in 1..1999)
        assertNotNull(read(*(fixed + text("x".repeat(room))).toTypedArray()))
        assertNull(read(*(fixed + text("x".repeat(room + 1))).toTypedArray()))
    }

    @Test fun missingWrongTypedEmptyAndHiddenMembersFallBackToContext() {
        for (name in listOf("title", "html", "fallback")) {
            assertNull(name, read(JsonObject(mock() - name)))
            for (bad in listOf(JsonNull, JsonPrimitive(5), JsonPrimitive(""), JsonPrimitive(" \u3000")))
                assertNull("$name: $bad", read(JsonObject(mock() + (name to bad))))
            for (bad in listOf("a\rb", "a\u200Bb", "a\u202Eb", "a\u0000b", "a\uD800b"))
                assertNull(name, read(JsonObject(mock() + (name to JsonPrimitive(bad)))))
        }
        assertNull(read(mock(title = "a\nb")))
        assertNull(read(mock(title = "a\tb")))
        assertNull(read(mock(fallback = "a\tb")))
        assertNotNull(read(mock(html = "a\n\tb", fallback = "a\nb")))
    }

    @Test fun markupIsAuthorDataAndUnknownPartsStillDropIndividually() {
        val html = "<script>alert(1)</script><form action='https://example.test'><input></form>"
        val part = mock(html = html)
        val unknown = buildJsonObject { put("type", "future") }
        assertEquals(read(part), read(unknown, part))
        assertEquals(html, (read(part)!!.parts.single() as Part.Mock).html)
    }
}
