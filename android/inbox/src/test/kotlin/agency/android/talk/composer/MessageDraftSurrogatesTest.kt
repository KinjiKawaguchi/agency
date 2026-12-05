package agency.android.talk.composer

import java.io.File
import kotlinx.serialization.json.*
import org.junit.Assert.*
import org.junit.Test

/** The composer says what the web's does of the texts with UTF-16 surrogates in testdata/message-text-surrogates.json: an unpaired one is a hidden character. */
class MessageDraftSurrogatesTest {
    private val corpus = Json.parseToJsonElement(
        File(System.getProperty("agency.fixtures"), "message-text-surrogates.json").readText(),
    ).jsonObject

    private fun textsOf(group: String): List<Pair<String, String>> = corpus.getValue(group).jsonArray.map { entry ->
        val units = entry.jsonObject.getValue("codeUnits").jsonArray.map { it.jsonPrimitive.int.toChar() }
        units.toCharArray().concatToString() to entry.jsonObject.getValue("why").jsonPrimitive.content
    }

    @Test fun aTextWithOnlyValidPairsIsAGoodDraftAndKeepsItsText() {
        val taken = textsOf("taken")
        assertTrue("the shared file lists texts to take", taken.isNotEmpty())
        for ((text, why) in taken) {
            val draft = messageDraft(text)
            assertNull(why, draft.problem)
            assertEquals(why, text, draft.text)
        }
    }

    @Test fun anUnpairedSurrogateMakesTheDraftHiddenAndItCannotBeSent() {
        val refused = textsOf("refused")
        assertTrue("the shared file lists texts to refuse", refused.isNotEmpty())
        val scope = MessageScope("https://example.test", "alice", agency.android.client.talk.ConversationKey("acme", "app", "builder"))
        for ((text, why) in refused) {
            assertEquals(why, MessageDraftProblem.HIDDEN, messageDraft(text).problem)
            val composition = MessageComposition(scope, "App builder", readiness = MessageReadiness.READY).edit(text)
            assertFalse(why, composition.canSubmit)
            assertNull(why, composition.begin().submission)
            assertEquals("what was written stays in the field: $why", text, composition.draft)
        }
    }
}
