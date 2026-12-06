package agency.android.client

import agency.android.client.node.wireJson
import agency.android.client.text.*
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** The message text rule against the texts every node, client and the harness share (docs/protocol.md, "Messages to agents"). */
class MessageTextTest {
    private val conversation = wireJson.parseToJsonElement(fixture("../conversation-text")).jsonObject
    private val surrogates = wireJson.parseToJsonElement(fixture("../message-text-surrogates")).jsonObject

    private fun texts(file: JsonObject, list: String): List<JsonElement> = file.getValue(list).jsonArray

    private fun ofCodeUnits(entry: JsonElement): String =
        String(entry.jsonObject.getValue("codeUnits").jsonArray.map { it.jsonPrimitive.int.toChar() }.toCharArray())

    @Test fun everySharedTakenTextIsTaken() {
        for (text in texts(conversation, "taken").map { it.jsonPrimitive.content }) {
            assertNull(text, messageTextProblem(text))
        }
    }

    @Test fun everySharedRefusedTextIsRefusedForItsReason() {
        for (entry in texts(conversation, "refused").map { it.jsonObject }) {
            val text = entry.getValue("text").jsonPrimitive.content
            val why = entry.getValue("why").jsonPrimitive.content
            val expected = if (why == "empty" || why == "only white space") MessageTextProblem.EMPTY else MessageTextProblem.HIDDEN
            assertEquals(why, expected, messageTextProblem(text))
        }
    }

    @Test fun aSurrogatePairIsTakenAndAnUnpairedOneIsHidden() {
        for (entry in texts(surrogates, "taken")) assertNull(entry.toString(), messageTextProblem(ofCodeUnits(entry)))
        for (entry in texts(surrogates, "refused")) {
            assertEquals(entry.toString(), MessageTextProblem.HIDDEN, messageTextProblem(ofCodeUnits(entry)))
        }
    }

    @Test fun theLimitCountsCodePointsOfTheTrimmedText() {
        val most = conversation.getValue("maxCharacters").jsonPrimitive.int
        assertEquals(MAX_MESSAGE_CHARACTERS, most)
        for (one in listOf("a", "あ", "👍")) {
            assertNull(messageTextProblem(one.repeat(most)))
            assertNull(messageTextProblem("  ${one.repeat(most)}\n"))
            assertEquals(MessageTextProblem.TOO_LONG, messageTextProblem(one.repeat(most + 1)))
        }
    }

    @Test fun theSignedTextIsTrimmedWithTheNodesWhitespace() {
        assertEquals("hello", messageText("　  hello\n\t "))
        assertEquals("first\nsecond", messageText("\nfirst\nsecond\n"))
        assertEquals(MessageTextProblem.EMPTY, messageTextProblem("\u0085 　"))
        assertEquals(MessageTextProblem.HIDDEN, messageTextProblem("\u001Cword"))
    }
}
