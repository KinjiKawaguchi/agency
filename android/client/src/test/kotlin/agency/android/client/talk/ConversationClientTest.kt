package agency.android.client.talk

import agency.android.client.expectFailure
import agency.android.client.node.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

class ConversationClientTest {
    @Test fun guestsCannotReadOrWriteEvenWhenCapabilitiesArePresent() {
        val client = client(guest = true)
        assertTrue(client.isGuest)
        assertFalse(client.available)
        assertFalse(client.canSearch)
        assertFalse(client.canMarkRead)
        expectFailure(Failure.NOT_ADMITTED) { client.list() }
        expectFailure(Failure.NOT_ADMITTED) { client.search("text") }
        expectFailure(Failure.NOT_ADMITTED) { client.conversation(key) }
        expectFailure(Failure.NOT_ADMITTED) { client.markRead(key, "reply-1") }
    }

    @Test fun eachFeatureRequiresItsOwnCapabilityBeforeAnyRequest() {
        val none = client(capabilities = allCapabilities - "agentMessages")
        assertFalse(none.isGuest)
        assertFalse(none.available)
        expectFailure(Failure.UPDATE_NODE) { none.list() }
        expectFailure(Failure.UPDATE_NODE) { none.conversation(key) }
        expectFailure(Failure.UPDATE_NODE) { none.search("text") }
        expectFailure(Failure.UPDATE_NODE) { none.markRead(key, "reply-1") }
        val noSearch = client(capabilities = allCapabilities - "conversationSearch")
        assertTrue(noSearch.available)
        assertTrue(noSearch.canMarkRead)
        assertFalse(noSearch.canSearch)
        expectFailure(Failure.UPDATE_NODE) { noSearch.search("text") }
        val noMarks = client(capabilities = allCapabilities - "conversationUnread")
        assertTrue(noMarks.canSearch)
        assertFalse(noMarks.canMarkRead)
        expectFailure(Failure.UPDATE_NODE) { noMarks.markRead(key, "reply-1") }
    }

    @Test fun searchesSendExactTextOnlyInThePostBodyWithTheWriteToken() {
        val query = "  日本語 & ?/# + \"🌱\"\n"
        val hit = """{"id":"reply-1","at":"2026-01-01T00:00:00Z","kind":"reply","text":"a matching line"}"""
        val answer = client { path, body ->
            assertEquals("/api/conversations/search", path)
            assertEquals(buildJsonObject { put("q", query) }, Json.parseToJsonElement(body!!))
            NodeResponse(200, listBody(fields(agent, "\"hit\":$hit,\"unread\":7")))
        }.search(query)
        assertEquals("a matching line", answer.agents.single().hit?.text)
        assertEquals(7L, answer.agents.single().unread)
        assertEquals(listOf(UnreadTeam("acme", "site")), answer.unavailable)
    }

    @Test fun searchValidationCountsScalarsAndDoesNotChangeTheQuery() {
        for (query in listOf("", " \t\n\u0085", "x".repeat(101), "🌱".repeat(101), "\uD800")) {
            expectFailure(Failure.INVALID_INPUT) { client().search(query) }
        }
        for (query in listOf("🌱".repeat(100), "\u001c", "x")) {
            client { _, body ->
                assertEquals(query, Json.parseToJsonElement(body!!).jsonObject["q"]!!.jsonPrimitive.content)
                NodeResponse(200, """{"agents":[],"unavailable":[]}""")
            }.search(query)
        }
    }

    @Test fun onlyAnExplicitReadMarkWritesAndItsCountIsTheNodesAnswer() {
        var posts = 0
        val client = client { path, body ->
            if (body == null) {
                assertEquals("/api/orgs/acme/teams/app/conversations/Agent_1", path)
                NodeResponse(200, conversation)
            } else {
                posts += 1
                assertEquals("/api/orgs/acme/teams/app/conversations/Agent_1/read", path)
                assertEquals("""{"through":"reply-1"}""", body)
                NodeResponse(200, """{"unread":9}""")
            }
        }
        assertEquals("Hello", client.conversation(key).entries.single().text)
        assertEquals(0, posts)
        assertEquals(9L, client.markRead(key, "reply-1").unread)
        assertEquals(1, posts)
    }

    @Test fun invalidRoutesAndReadMarksNeverReachTheTransport() {
        for (target in listOf("", ".", "..", "a/b", "a%2fb", "a?b", "a#b", "é", "a".repeat(121))) {
            expectFailure(Failure.INVALID_INPUT) { client().conversation(key.copy(talkWith = target)) }
            expectFailure(Failure.INVALID_INPUT) { client().markRead(key.copy(talkWith = target), "id") }
        }
        expectFailure(Failure.INVALID_INPUT) { client().conversation(key.copy(org = "..")) }
        expectFailure(Failure.INVALID_INPUT) { client().markRead(key.copy(team = "a/b"), "id") }
        for (through in listOf("", "a".repeat(201), "🌱".repeat(201), "id\n", "id\u0085", "\uD800")) {
            expectFailure(Failure.INVALID_INPUT) { client().markRead(key, through) }
        }
        client { _, _ -> NodeResponse(200, """{"unread":4294967295}""") }
            .markRead(key, "🌱".repeat(200)).also { assertEquals(4_294_967_295L, it.unread) }
    }

    @Test fun httpOutcomesKeepTheirStatusButNeverTheirTextAndAreNotRetried() {
        for (status in listOf(302, 401, 403, 404, 429, 500, 503)) {
            var calls = 0
            val client = client { _, _ -> calls += 1; NodeResponse(status, "node's private error text") }
            for (call in listOf<() -> Any>({ client.list() }, { client.search("q") },
                { client.conversation(key) }, { client.markRead(key, "id") })) {
                val error = assertThrows(ConversationHttpFailure::class.java) { call() }
                assertEquals(status, error.status)
                assertFalse(error.toString().contains("private"))
            }
            assertEquals(4, calls)
        }
    }

    @Test fun onlyTheExactStaleWriteTokenFailureGetsOneRetry() {
        var calls = 0
        val client = client { _, _ ->
            calls += 1
            if (calls == 1) NodeResponse(403, """{"error":"missing or wrong write token"}""")
            else NodeResponse(200, listBody())
        }
        client.search("q")
        assertEquals(2, calls)
        calls = 0
        val stillStale = client { _, _ ->
            calls += 1
            NodeResponse(403, """{"error":"missing or wrong write token"}""")
        }
        assertEquals(403, assertThrows(ConversationHttpFailure::class.java) { stillStale.search("q") }.status)
        assertEquals(2, calls)
    }
}
