package agency.android.talk.composer

import agency.android.client.talk.Conversation
import agency.android.client.talk.ConversationEntry
import agency.android.talk.TalkWords
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #3256: a message that did not arrive says why in the web's sentence for its refusal, and never the node's words. */
class MessageRefusalTest {
    private val en = TalkWords.forLanguage("en")
    private val ja = TalkWords.forLanguage("ja")

    @Test fun eachRefusalTheNodeRepeatsIsSaidInItsOwnSentence() {
        val said = mapOf(
            "the message expired, or its time is too far ahead" to "Not delivered. It expired before the agent took it.",
            "this team takes no messages now" to "Not delivered. This team is not taking messages now.",
            "this device cannot write to agents: its key is not kept as this team takes" to "Not delivered. This app’s key is not kept where this team takes it.",
            "only the owner of this team writes to its agents" to "Not delivered. Only the team owner can write to this team’s agents.",
            "no agent of this team takes messages at that target" to "Not delivered. This agent is not taking messages now.",
            "the team's runtime refused the message" to "Not delivered. The team’s runtime did not take it.",
            "the team's runtime refused the message: custody" to "Not delivered. This app’s key is not kept where this team takes it.",
            "the team's runtime refused the message: owner" to "Not delivered. Only the team owner can write to this team’s agents.",
            "the team's runtime refused the message: expired" to "Not delivered. It expired before the agent took it.",
            "the team's runtime refused the message: signature" to "Not delivered. The team’s runtime did not take it (the signature does not match).",
            "the team's runtime refused the message: device" to
                "Not delivered. The team’s runtime did not take it (the browser or app that signs does not match its registration).",
            "the team's runtime refused the message: definition" to "Not delivered. The team’s runtime did not take it (it does not match the team’s definition).",
            "the team's runtime refused the message: malformed" to "Not delivered. The team’s runtime did not take it (the message is not in the right form).",
        )
        for ((reason, line) in said) assertEquals(reason, line, statusLine(refused(reason), conversation(), en))
    }

    @Test fun aReasonNotOnTheListOrNoneIsTheTeamNodesOwnAndIsNotQuoted() {
        for (reason in listOf(null, "", "SECRET NODE ENGLISH ERROR", "the team's runtime refused the message: ", "the team's runtime refused the message: other",
            "The message expired, or its time is too far ahead", "this team takes no messages now.")) {
            assertEquals(reason, "Not delivered. The team’s node did not take it.", statusLine(refused(reason), conversation(), en))
            assertEquals(reason, "届きませんでした。チームのノードが受け付けませんでした。", statusLine(refused(reason), conversation(), ja))
        }
    }

    @Test fun anExpiredMessageSaysItExpiredWhateverTheReason() {
        for (reason in listOf(null, "this team takes no messages now"))
            assertEquals("届きませんでした。エージェントが受け取る前に、期限が切れました。", statusLine(refused(reason).copy(state = "expired"), conversation(), ja))
    }

    @Test fun theJapaneseKeySentenceNamesThisAppAndTheRuntimeReasonSitsInItsSentence() {
        assertEquals("届きませんでした。このアプリの鍵は、このチームが受け付ける場所にありません。",
            statusLine(refused("this device cannot write to agents: its key is not kept as this team takes"), conversation(), ja))
        assertEquals("届きませんでした。チームのランタイムが受け付けませんでした（署名が合いません）。",
            statusLine(refused("the team's runtime refused the message: signature"), conversation(), ja))
    }

    @Test fun everyRefusalHasItsWordsInBothLanguages() {
        for (words in listOf(en, ja)) {
            for (kind in MessageRefusal.Kind.entries) assertTrue(kind.key, refusalLine(kind, words).length > words.text("refusal.lead").length)
            for (reason in MessageRefusal.RuntimeReason.entries) assertFalse(reason.key, refusalLine(reason, words).contains("{"))
        }
    }

    @Test fun aSendTheHomeNodeTurnedDownIsNotSentAndOtherStatesKeepTheirLines() {
        assertEquals("Not sent. The node did not accept it.", statusLine(refused(null), conversation(), en, "REFUSED"))
        assertEquals("Waiting for Writer", statusLine(refused(null).copy(state = "queued"), conversation(), en))
        assertNull(statusLine(refused(null).copy(state = "delivered"), conversation(), en))
    }

    @Test fun aMessageKeptHereSaysItIsBeingSentUntilTheNodeHoldsItAndThenSaysWhatTheNodeSays() {
        val mine = ConversationEntry("m1", "2026-12-07T00:00:00Z", "message", "Please read")
        assertEquals("Sending…", statusLine(mine, conversation(), en, "QUEUED"))
        assertEquals("送信中…", statusLine(mine, conversation(), ja, "QUEUED"))
        assertEquals("Waiting for Writer", statusLine(mine.copy(state = "queued"), conversation(), en, "QUEUED"))
        assertNull(statusLine(mine.copy(state = "delivered"), conversation(), en, "QUEUED"))
        assertNotEquals("Sending…", statusLine(mine, conversation(), en))
    }

    private fun refused(reason: String?) = ConversationEntry("m1", "2026-12-07T00:00:00Z", "message", "Please read", "refused", reason)
    private fun conversation() = Conversation("acme", "app", "App", "writer", "Writer", false, emptyList())
}
