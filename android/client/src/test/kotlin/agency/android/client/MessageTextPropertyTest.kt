package agency.android.client

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.talk.checkedMessageText
import kotlin.random.Random
import org.junit.Assert.*
import org.junit.Test

/** Generated bounded scalar strings: validation preserves accepted text, and failures never echo it. */
class MessageTextPropertyTest {
    @Test fun generatedScalarStringsKeepTheirExactTextAtTheWireLimit() {
        val random = Random(1857)
        val lengths = listOf(0, 1, 3999, 4000, 4001) + List(128) { random.nextInt(1, 4101) }
        for (length in lengths) {
            val text = generatedText(random, length)
            if (length in 1..4000) assertEquals(text, checkedMessageText(text))
            else refused(text)
        }
    }

    @Test fun generatedControlAndSurrogateInsertionsNeverPassOrLeakText() {
        val random = Random(1247)
        val hidden = listOf(0, 8, 13, 31, 127, 159, 0x200B, 0x202E, 0x2066, 0xFEFF, 0xD800, 0xDFFF)
        repeat(128) {
            val text = generatedText(random, random.nextInt(1, 121))
            val scalar = random.nextInt(text.codePointCount(0, text.length) + 1)
            val at = text.offsetByCodePoints(0, scalar)
            val bad = hidden[random.nextInt(hidden.size)].toChar()
            refused(text.substring(0, at) + bad + text.substring(at))
        }
    }

    private fun generatedText(random: Random, length: Int): String {
        val alphabet = listOf(0x61, 0xE9, 0x301, 0x65E5, 0x672C, 0x1F600, 0x20, 9, 10)
        return (0 until length).joinToString("") { index ->
            String(Character.toChars(if (index == 0) 0x61 else alphabet[random.nextInt(alphabet.size)]))
        }
    }

    private fun refused(text: String) {
        val failure = assertThrows(NodeFailure::class.java) { checkedMessageText(text) }
        assertEquals(Failure.INVALID_INPUT, failure.reason)
        assertEquals("INVALID_INPUT", failure.message)
    }
}
