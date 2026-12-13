package agency.android.client

import agency.android.client.inbox.explanation.*
import agency.android.client.node.NodeClient
import agency.android.client.node.NodeResponse
import agency.android.client.node.NodeTransport
import agency.android.client.node.wireJson
import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** A request's `page` (docs/protocol.md, "Request pages"): what the client keeps of it, the bounds the node holds it to, and what a node without the capability gives. */
class RequestPageTest {
    private val sample = wireJson.parseToJsonElement(File(System.getProperty("agency.fixtures"), "../request-page.sample.json").readText()).jsonObject
    private val raw = sample.getValue("explanation").jsonObject
    // The sample has an empty context, which a node fills with the summary and the fallback: a client reads the explanation against the context it was given.
    private val context = raw.getValue("summary").jsonPrimitive.content
    private val samplePage = raw.getValue("page").jsonObject

    private fun withPage(html: String, fallback: String, base: JsonObject = raw) =
        JsonObject(base + ("page" to buildJsonObject { put("html", html); put("fallback", fallback) }))
    private fun read(explanation: JsonElement) = readExplanation(explanation, context)
    private fun text(length: Int, unit: String) = unit.repeat(length)

    @Test fun theSharedPageIsKeptAsTheNodeGaveIt() {
        val explanation = read(raw)!!
        assertEquals(RequestPage(samplePage.getValue("html").jsonPrimitive.content, samplePage.getValue("fallback").jsonPrimitive.content), explanation.page)
        assertEquals(raw.getValue("parts").jsonArray.size, explanation.parts.size)
    }

    @Test fun thePageHandsOverTheHtmlAndTheFallbackThatWereRead() {
        val page = read(raw)!!.page!!
        assertEquals(samplePage.getValue("html").jsonPrimitive.content, page.html)
        assertEquals(samplePage.getValue("fallback").jsonPrimitive.content, page.fallback)
    }

    @Test fun theLineBreaksAndTabsAPageMayHoldAreKeptAndTheFallbackMayHoldOnlyLineFeeds() {
        val html = "<!doctype html>\r\n<p>\tone</p>\n"
        assertEquals(RequestPage(html, "Two lines.\nThe second."), read(withPage(html, "Two lines.\nThe second."))!!.page)
        assertNull(read(withPage(html, "A\ttab"))!!.page)
        assertNull(read(withPage(html, "A\rreturn"))!!.page)
    }

    @Test fun aControlOrHiddenCharacterOtherThanThoseLeavesThePageOutAndTheRestStays() {
        for (character in listOf("\u0000", "\u0001", "\u001B", "\u007F", "\u0085", "​", "‮", " ", "﻿")) {
            val explanation = read(withPage("<p>a${character}b</p>", "Words."))!!
            assertNull("U+%04X in the page".format(character.codePointAt(0)), explanation.page)
            assertEquals("U+%04X: the rest stays".format(character.codePointAt(0)), raw.getValue("parts").jsonArray.size, explanation.parts.size)
            assertNull("U+%04X in the fallback".format(character.codePointAt(0)), read(withPage("<p>a</p>", "a${character}b"))!!.page)
        }
    }

    @Test fun thePageIsHeldToItsBoundInCharactersAndTheFallbackToItsOwn() {
        for (unit in listOf("x", "😀")) {
            assertNotNull(read(withPage(text(PAGE_HTML_LIMIT, unit), "Words."))!!.page)
            assertNull(read(withPage(text(PAGE_HTML_LIMIT + 1, unit), "Words."))!!.page)
            assertNotNull(read(withPage("<p>a</p>", text(PAGE_FALLBACK_LIMIT, unit)))!!.page)
            assertNull(read(withPage("<p>a</p>", text(PAGE_FALLBACK_LIMIT + 1, unit)))!!.page)
        }
        assertEquals(200_000, PAGE_HTML_LIMIT)
        assertEquals(2_000, PAGE_FALLBACK_LIMIT)
    }

    @Test fun anEmptyOrBlankPageOrFallbackLeavesThePageOut() {
        for (blank in listOf("", " ", "\n\t\r ", " ", "　")) {
            assertNull("blank html", read(withPage(blank, "Words."))!!.page)
            assertNull("blank fallback", read(withPage("<p>a</p>", blank))!!.page)
        }
    }

    @Test fun aPageThatIsNotAnObjectOrLacksAMemberLeavesThePageOutAndNotTheExplanation() {
        val bad = listOf(JsonPrimitive("page"), JsonPrimitive(1), JsonArray(emptyList()), JsonNull,
            buildJsonObject { put("html", "<p>a</p>") }, buildJsonObject { put("fallback", "Words.") },
            buildJsonObject { put("html", 1); put("fallback", "Words.") }, buildJsonObject { put("html", "<p>a</p>"); put("fallback", JsonNull) })
        for (page in bad) {
            val explanation = read(JsonObject(raw + ("page" to page)))
            assertNotNull(page.toString(), explanation)
            assertNull(page.toString(), explanation!!.page)
            assertEquals(page.toString(), raw.getValue("parts").jsonArray.size, explanation.parts.size)
        }
    }

    @Test fun thePagesTextIsOutsideTheWholeLimitButItsFallbackCountsInIt() {
        val wholeLimit = 30_000
        val base = JsonObject(raw + ("parts" to JsonArray(emptyList())))
        fun filler(characters: Int) = buildJsonObject { put("type", "text"); put("text", "x".repeat(characters)) }
        fun counted(explanation: JsonObject, fallback: String): Int {
            val blank = withPage("", fallback, explanation).toString()
            return blank.codePointCount(0, blank.length)
        }
        // Whole explanations of exactly the limit: some whole parts of 2,000 characters and one that fills what is left.
        val full = (10..20).firstNotNullOf { count ->
            val whole = JsonObject(base + ("parts" to JsonArray(List(count - 1) { filler(2000) } + filler(0))))
            val room = wholeLimit - counted(whole, "Words.")
            if (room in 1..2000) JsonObject(base + ("parts" to JsonArray(List(count - 1) { filler(2000) } + filler(room)))) else null
        }
        assertEquals(wholeLimit, counted(full, "Words."))
        assertNotNull("a page of the longest length beside a whole explanation at its limit", read(withPage(text(PAGE_HTML_LIMIT, "x"), "Words.", full)))
        assertNull("one character more in the fallback passes the whole limit", read(withPage(text(PAGE_HTML_LIMIT, "x"), "Words.!", full)))
    }

    @Test fun theFallbackIsSearchedAndThePageIsNot() {
        val explanation = read(withPage("<p>hiddenmarkup</p>", "The words that stand in for it."))!!
        assertTrue(explanation.searchTexts().contains("The words that stand in for it."))
        assertFalse(explanation.searchTexts().any { it.contains("hiddenmarkup") })
        assertFalse(read(raw)!!.searchTexts().any { it.contains(samplePage.getValue("html").jsonPrimitive.content) })
    }

    @Test fun anExplanationOfAPageAloneHasContent() {
        val empty = buildJsonObject {
            put("summary", ""); put("background", buildJsonObject { put("about", ""); put("whyNow", ""); put("ifNobodyDecides", "") })
            put("parts", JsonArray(emptyList())); put("page", samplePage)
        }
        val explanation = readExplanation(empty, "")
        assertNotNull(explanation)
        assertEquals(RequestPage(samplePage.getValue("html").jsonPrimitive.content, samplePage.getValue("fallback").jsonPrimitive.content), explanation!!.page)
        assertNull(readExplanation(JsonObject(empty - "page"), ""))
    }

    private fun client(capabilities: String): NodeClient {
        val base = wireJson.parseToJsonElement(fixture("team-snapshot-local")).jsonObject
        val view = base.getValue("view").jsonObject
        val request = view.getValue("requests").jsonArray.first().jsonObject
        val rich = JsonObject(request + mapOf("context" to JsonPrimitive(context), "explanation" to raw))
        val snapshot = JsonObject(base + ("view" to JsonObject(view + ("requests" to JsonArray(listOf(rich) + view.getValue("requests").jsonArray.drop(1))))))
        return NodeClient(NodeTransport { path, _, _ -> NodeResponse(200, when (path) {
            "/api/about" -> about.replace("deviceCustody", capabilities)
            "/api/me" -> fixture("me")
            "/api/decisions?limit=20" -> fixture("decision-log")
            else -> snapshot.toString()
        }) }, release)
    }

    @Test fun aNodeWithoutTheCapabilityGivesNoPageAndKeepsTheRestOfTheExplanation() {
        val withPages = client("richRequests\",\"requestPages").inbox().requests.first().request.explanation
        assertEquals(raw, withPages)
        val withoutPages = client("richRequests").inbox().requests.first().request.explanation
        assertEquals(JsonObject(raw - "page"), withoutPages)
        assertNull(client("requestPages").inbox().requests.first().request.explanation)
    }

    @Test fun withoutPageTakesOnlyThePageMember() {
        assertEquals(JsonObject(raw - "page"), withoutPage(raw))
        assertNull(withoutPage(null))
        assertEquals(JsonPrimitive(42), withoutPage(JsonPrimitive(42)))
    }
}
