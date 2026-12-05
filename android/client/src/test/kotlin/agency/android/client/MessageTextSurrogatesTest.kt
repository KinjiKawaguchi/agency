package agency.android.client

import agency.android.client.node.Failure
import agency.android.client.node.NodeFailure
import agency.android.client.node.wireJson
import agency.android.client.talk.checkedMessageText
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** The texts with UTF-16 surrogates that every client of a node's messages must take or refuse (testdata/message-text-surrogates.json). */
class MessageTextSurrogatesTest {
    private val corpus = wireJson.parseToJsonElement(fixture("../message-text-surrogates")).jsonObject

    private fun textsOf(group: String): List<Pair<String, String>> = corpus.getValue(group).jsonArray.map { entry ->
        val units = entry.jsonObject.getValue("codeUnits").jsonArray.map { it.jsonPrimitive.int.toChar() }
        units.toCharArray().concatToString() to entry.jsonObject.getValue("why").jsonPrimitive.content
    }

    @Test fun takesEveryTextWithOnlyValidPairsUnchanged() {
        val taken = textsOf("taken")
        assertTrue("the shared file lists texts to take", taken.isNotEmpty())
        for ((text, why) in taken) assertEquals(why, text, checkedMessageText(text))
    }

    @Test fun refusesEveryTextWithAnUnpairedSurrogateWithoutNamingTheWords() {
        val refused = textsOf("refused")
        assertTrue("the shared file lists texts to refuse", refused.isNotEmpty())
        for ((text, why) in refused) {
            val failure = assertThrows(why, NodeFailure::class.java) { checkedMessageText(text) }
            assertEquals(why, Failure.INVALID_INPUT, failure.reason)
            assertEquals(why, "INVALID_INPUT", failure.message)
        }
    }
}
