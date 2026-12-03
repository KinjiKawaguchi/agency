package agency.android.client

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.node.wireJson
import java.lang.reflect.InvocationTargetException
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Ignore
import org.junit.Test

/** The signed message boundary validates its exact input, independently of composer trimming. */
@Ignore("#1857")
class MessageTextCriteriaTest {
    @Test fun sharedConversationTextsAreAcceptedOrRefusedWithoutRewriting() {
        val corpus = wireJson.parseToJsonElement(fixture("../conversation-text")).jsonObject
        assertEquals(4000, corpus.getValue("maxCharacters").jsonPrimitive.int)
        for (text in corpus.getValue("taken").jsonArray) {
            val raw = text.jsonPrimitive.content
            assertEquals(raw, checked(raw))
        }
        for (entry in corpus.getValue("refused").jsonArray) {
            refused(entry.jsonObject.getValue("text").jsonPrimitive.content)
        }
    }

    @Test fun scalarLimitIncludesWhitespaceAndDoesNotCountUtf16Units() {
        for (text in listOf("a", "a".repeat(4000), "😀".repeat(4000), "e\u0301".repeat(2000))) {
            assertEquals(text, checked(text))
        }
        for (text in listOf("a".repeat(4001), "😀".repeat(4001), " " + "a".repeat(4000),
            "a".repeat(4000) + " ", "\uD800", "\uDC00", "a\uD800b")) refused(text)
    }

    @Test fun acceptedWhitespaceAndAuthoredPunctuationRemainExact() {
        val raw = " \n\t/begin <b>literal</b> 日本語 😀\t\n "
        assertEquals(raw, checked(raw))
        for (text in listOf("", " \n\t ", "\u00A0\u3000")) refused(text)
    }

    @Test fun controlsCannotBeHiddenByTrimmingOrDisplayReplacement() {
        for (code in (0..31) + (127..159)) {
            if (code == 9 || code == 10) continue
            val char = code.toChar()
            for (text in listOf("${char}message", "mes${char}sage", "message$char")) refused(text)
        }
        for (text in listOf("\uFEFFmessage", "message\uFEFF", "\u2028message", "message\u2029")) refused(text)
    }

    @Test fun sharedHiddenCharactersAreRefusedButExactSubdivisionFlagsRemain() {
        val corpus = wireJson.parseToJsonElement(fixture("../label-hidden-chars")).jsonObject
        for (range in corpus.getValue("hidden").jsonArray) {
            val ends = range.jsonArray.map { it.jsonPrimitive.content.toInt(16) }
            for (code in ends[0]..ends[1]) {
                if (code == 9 || code == 10) continue
                refused("a${String(Character.toChars(code))}b")
            }
        }
        for (sequence in corpus.getValue("keptSequences").jsonArray) {
            val flag = sequence.jsonArray.joinToString("") { String(Character.toChars(it.jsonPrimitive.content.toInt(16))) }
            assertEquals("a${flag}b", checked("a${flag}b"))
            refused(flag + String(Character.toChars(0xE0061)))
        }
    }

    private fun refused(raw: String) {
        val failure = assertThrows(NodeFailure::class.java) { checked(raw) }
        assertEquals(Failure.INVALID_INPUT, failure.reason)
        assertEquals("INVALID_INPUT", failure.message)
    }

    // Resolve the public boundary at runtime so ignored criteria compile before it is introduced.
    private fun checked(raw: String): String {
        val method = try {
            Class.forName("agency.android.client.talk.MessageTextKt")
                .getMethod("checkedMessageText", String::class.java)
        } catch (_: ReflectiveOperationException) {
            throw AssertionError("#1857 requires a checkedMessageText boundary before signing")
        }
        return try { method.invoke(null, raw) as String }
        catch (failure: InvocationTargetException) { throw requireNotNull(failure.cause) }
    }
}
