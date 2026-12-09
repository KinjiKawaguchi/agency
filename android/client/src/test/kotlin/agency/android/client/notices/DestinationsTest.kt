package agency.android.client.notices

import agency.android.client.node.*
import java.time.Instant
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** The places the node sends notices to: both lists are asked, a missing list is none, and what is read of an entry is its id, its name and when it registered. */
class DestinationsTest {
    private val release = AppRelease("1.0.0", "1")
    private fun browser(id: String = "b1", label: String = "Chrome (MacBook)", at: String = "2026-12-01T10:00:00Z") =
        """{"id":"$id","endpoint":"push.example…ab12cd34","label":"$label","registeredAt":"$at","events":["request"],"keyId":"k"}"""
    private fun app(id: String = "a1", label: String = "iPhone", at: String = "2026-12-02T10:00:00.5Z") =
        """{"id":"$id","token":"…ab12cd34","environment":"production","label":"$label","registeredAt":"$at","events":["request","device"]}"""
    private fun subscriptions(vararg entries: String) = """{"subscriptions":[${entries.joinToString(",")}]}"""
    private fun tokens(vararg entries: String) = """{"tokens":[${entries.joinToString(",")}]}"""

    private fun client(subscriptions: Pair<Int, String>, tokens: Pair<Int, String>, asked: MutableList<String> = mutableListOf()) = NodeClient(NodeTransport { path, _, _ ->
        asked += path
        val (status, body) = if (path == "/api/push/subscriptions") subscriptions else tokens
        NodeResponse(status, body)
    }, release)
    private fun read(subscriptions: String? = subscriptions(), tokens: String? = tokens()) = readDestinations(subscriptions, tokens)
    private fun refused(subscriptions: String? = subscriptions(), tokens: String? = tokens()): Failure? =
        try { readDestinations(subscriptions, tokens); null } catch (failure: NodeFailure) { failure.reason }

    @Test fun bothListsAreAskedAndTheBrowsersComeFirstEachInTheNodesOrder() {
        val asked = mutableListOf<String>()
        val list = client(200 to subscriptions(browser("b1"), browser("b2", "Safari")), 200 to tokens(app("a1")), asked).destinations()
        assertEquals(listOf("/api/push/subscriptions", "/api/push/tokens"), asked)
        assertEquals(listOf("b1", "b2", "a1"), list.destinations.map { it.id })
        assertEquals(listOf(DestinationKind.BROWSER, DestinationKind.BROWSER, DestinationKind.APP), list.destinations.map { it.kind })
        assertEquals(Destination(DestinationKind.BROWSER, "b1", "Chrome (MacBook)", Instant.parse("2026-12-01T10:00:00Z")), list.destinations[0])
        assertEquals(Instant.parse("2026-12-02T10:00:00.5Z"), list.destinations[2].registeredAt)
    }

    @Test fun aNodeWithoutOneOfTheListsSendsNowhereOfThatKindAndThatIsAnAnswer() {
        assertEquals(listOf("a1"), client(404 to "", 200 to tokens(app("a1"))).destinations().destinations.map { it.id })
        assertEquals(listOf("b1"), client(200 to subscriptions(browser("b1")), 404 to "").destinations().destinations.map { it.id })
        assertTrue(client(404 to "", 404 to "").destinations().destinations.isEmpty())
    }

    @Test fun aRedirectASignInPageAndAnyOtherStatusAreFailuresOfTheirOwnKind() {
        for (status in listOf(301, 302, 401, 403)) {
            for (which in 0..1) {
                val ok = 200 to (if (which == 0) tokens() else subscriptions())
                val bad = status to ""
                val failure = try { (if (which == 0) client(bad, ok) else client(ok, bad)).destinations(); null } catch (failure: NodeFailure) { failure.reason }
                assertEquals("$status of list $which", Failure.NOT_ADMITTED, failure)
            }
        }
        for (status in listOf(400, 429, 500, 503)) {
            val failure = try { client(status to "", 200 to tokens()).destinations(); null } catch (failure: NodeFailure) { failure.reason }
            assertEquals(Failure.REJECTED, failure)
        }
    }

    @Test fun aListThatIsNotWhatTheNodeSaysRefusesTheWholeAnswer() {
        for (bad in listOf("null", "{}", "[]", "{", """{"subscriptions":null}""", """{"subscriptions":{}}""", """{"tokens":[]}""")) assertEquals(bad, Failure.INVALID_RESPONSE, refused(subscriptions = bad))
        assertEquals(Failure.INVALID_RESPONSE, refused(tokens = """{"subscriptions":[]}"""))
    }

    @Test fun oneEntryThatCannotBeReadRefusesTheWholeAnswerWhereverItStands() {
        val bad = listOf(
            browser().replace("\"id\":\"b1\",", ""), browser().replace("\"id\":\"b1\"", "\"id\":5"), browser(id = ""), browser(id = "a/b"), browser(id = "x".repeat(129)),
            browser().replace("\"label\":\"Chrome (MacBook)\",", ""), browser(label = ""), browser(label = "   "), browser().replace("\"label\":\"Chrome (MacBook)\"", "\"label\":7"),
            browser(at = "yesterday"), browser(at = "2026-12-01"), browser(at = "2026-13-45T10:00:00Z"), browser(at = "2026-12-01T10:00:00+09:00"), browser().replace("\"registeredAt\":\"2026-12-01T10:00:00Z\",", ""))
        for (entry in bad) {
            assertEquals(entry, Failure.INVALID_RESPONSE, refused(subscriptions = subscriptions(browser("ok"), entry, browser("also-ok"))))
            assertEquals(entry, Failure.INVALID_RESPONSE, refused(tokens = tokens(entry)))
        }
        assertEquals(Failure.INVALID_RESPONSE, refused(subscriptions = subscriptions("5")))
    }

    @Test fun anIdIsNotRepeatedInAListAndNotMoreThanAHundredAreRead() {
        assertEquals(Failure.INVALID_RESPONSE, refused(subscriptions = subscriptions(browser("same"), browser("same"))))
        assertEquals(Failure.INVALID_RESPONSE, refused(tokens = tokens(app("same"), app("same"))))
        assertEquals("a browser and an app may share an id", 2, read(subscriptions(browser("same")), tokens(app("same"))).destinations.size)
        assertEquals(100, read(subscriptions(*(1..100).map { browser("b$it") }.toTypedArray())).destinations.size)
        assertEquals(Failure.INVALID_RESPONSE, refused(subscriptions = subscriptions(*(1..101).map { browser("b$it") }.toTypedArray())))
        assertEquals(Failure.INVALID_RESPONSE, refused(tokens = tokens(*(1..101).map { app("a$it") }.toTypedArray())))
    }

    @Test fun aNameIsMadePrintableAndCutAndNothingThatIdentifiesAPlaceIsRead() {
        assertEquals("A?B", read(subscriptions(browser(label = "A\\u202eB"))).destinations.single().label)
        val longest = "😀".repeat(200)
        assertEquals(longest, read(subscriptions(browser(label = longest))).destinations.single().label)
        assertEquals("a name over 200 code points is cut, not refused", longest, read(subscriptions(browser(label = longest + "x"))).destinations.single().label)
        val entry = read(subscriptions(browser()), tokens(app())).destinations.toString()
        for (secret in listOf("push.example", "ab12cd34", "production", "keyId")) assertTrue("$secret is not kept", secret !in entry)
    }
}
