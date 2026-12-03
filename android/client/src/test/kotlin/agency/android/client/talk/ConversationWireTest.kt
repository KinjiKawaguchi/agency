package agency.android.client.talk

import agency.android.client.expectFailure
import agency.android.client.node.*
import org.junit.Assert.*
import org.junit.Test

class ConversationWireTest {
    @Test fun anAbsentUnreadOrLastLineDoesNotBecomeZeroOrAnEntry() {
        val answer = client { _, _ -> NodeResponse(200, listBody()) }.list()
        val row = answer.agents.single()
        assertEquals(key, row.key)
        assertNull(row.unread)
        assertNull(row.last)
        assertNull(row.hit)
        assertNull(row.state)
        assertTrue(row.isAwaitingReply)
        assertEquals(listOf(UnreadTeam("acme", "site")), answer.unavailable)
        assertNull(client { _, _ -> NodeResponse(200, conversation) }.conversation(key).readAt)
    }

    @Test fun unreadNeedsItsCapabilityButSearchingDoesNotEraseOtherListValues() {
        val row = fields(agent, "\"unread\":0,\"last\":{\"at\":\"2026-01-01T00:00:00Z\",\"kind\":\"reply\",\"text\":\"Last line\"}")
        val noMarks = client(capabilities = allCapabilities - "conversationUnread") { _, _ -> NodeResponse(200, listBody(row)) }
        assertNull(noMarks.list().agents.single().unread)
        assertNull(noMarks.search("q").agents.single().unread)
        val noSearch = client(capabilities = allCapabilities - "conversationSearch") { _, _ -> NodeResponse(200, listBody(row)) }
        assertEquals(0L, noSearch.list().agents.single().unread)
        assertEquals("Last line", noSearch.list().agents.single().last?.text)
    }

    @Test fun malformedListsAndCountsFailRatherThanStandingInForAnAnswer() {
        for (body in listOf("{}", """{"agents":[]}""", """{"unavailable":[]}""",
            listBody(agent.replace(",\"isAwaitingReply\":true", "")),
            listBody("$agent,$agent"))) {
            expectFailure(Failure.INVALID_RESPONSE) { client { _, _ -> NodeResponse(200, body) }.list() }
        }
        for (count in listOf("-1", "4294967296", "1.5", "null")) {
            expectFailure(Failure.INVALID_RESPONSE) {
                client { _, _ -> NodeResponse(200, """{"unread":$count}""") }.markRead(key, "id")
            }
            if (count != "null") expectFailure(Failure.INVALID_RESPONSE) {
                client { _, _ -> NodeResponse(200, listBody(fields(agent, "\"unread\":$count"))) }.list()
            }
        }
        expectFailure(Failure.INVALID_RESPONSE) { client { _, _ -> NodeResponse(200, "{}") }.markRead(key, "id") }
    }

    @Test fun conversationIdentityAndEntryRequirementsAreChecked() {
        for (body in listOf(conversation.replace("\"acme\"", "\"other\""),
            conversation.replace("\"app\"", "\"other\""),
            conversation.replace("\"Agent_1\"", "\"Other\""),
            conversation.replace(",\"entries\":[$entry]", ""),
            conversation.replace("[$entry]", "[$entry,$entry]"),
            conversation.replace(",\"text\":\"Hello\"", ""),
            conversation.replace(",\"inReplyTo\":[]", ""),
            conversation.replace("reply-1", ""),
            conversation.replace("reply-1", "a".repeat(201)),
            conversation.replace("\"kind\":\"reply\"", "\"kind\":\"message\""))) {
            expectFailure(Failure.INVALID_RESPONSE) { client { _, _ -> NodeResponse(200, body) }.conversation(key) }
        }
    }

    @Test fun heldAndUnknownEntriesDoNotExposeInjectedTextAndKeepTheirPlace() {
        for (kind in listOf("held", "future")) {
            val body = conversation.replace("\"kind\":\"reply\"", "\"kind\":\"$kind\"")
            val read = client { _, _ -> NodeResponse(200, body) }.conversation(key)
            assertEquals("reply-1", read.entries.single().id)
            assertEquals(kind, read.entries.single().kind)
            assertNull(read.entries.single().text)
        }
        val message = entry.replace("\"kind\":\"reply\"", "\"kind\":\"message\",\"state\":\"future\"")
        val body = conversation.replace(entry, message)
        assertEquals("future", client { _, _ -> NodeResponse(200, body) }.conversation(key).entries.single().state)
        val again = conversation.replace(entry, fields(entry, "\"isWrittenAgain\":true"))
        assertTrue(client { _, _ -> NodeResponse(200, again) }.conversation(key).entries.single().isWrittenAgain)
    }

    @Test fun aNameOnlySearchHasNoHitAndOnlySearchAnswersCanCarryHits() {
        assertNull(client { _, _ -> NodeResponse(200, listBody()) }.search("Agent").agents.single().hit)
        val row = fields(agent, "\"hit\":{\"id\":\"reply-1\",\"at\":\"2026-01-01T00:00:00Z\",\"kind\":\"reply\",\"text\":\"line\"}")
        assertNull(client { _, _ -> NodeResponse(200, listBody(row)) }.list().agents.single().hit)
        assertEquals("line", client { _, _ -> NodeResponse(200, listBody(row)) }.search("q").agents.single().hit?.text)
    }
}
