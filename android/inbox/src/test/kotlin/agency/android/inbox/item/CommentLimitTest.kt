package agency.android.inbox.item

import org.junit.Assert.*
import org.junit.Test

class CommentLimitTest {
    private val item = fixtureItem()

    @Test fun limitAndExcessCountScalarsAfterNodeWhitespaceTrim() {
        val at = "a".repeat(3999) + "😀"
        for (padding in listOf("", " \t\n", "\u0085\u00A0\u2003\u3000")) {
            val draft = ItemDraft(item.key, "go", padding + at + padding)
            assertEquals(0, draft.charactersOver)
            assertEquals(at, item.response(draft)!!.text)
            assertEquals(at, item.response(draft, true)!!.text)
            val over = draft.copy(text = padding + at + "😀" + padding)
            assertEquals(1, over.charactersOver)
            assertNull(item.response(over))
            assertNull(item.response(over, true))
        }
        assertEquals(0, ItemDraft(item.key, text = "😀".repeat(4000)).charactersOver)
        assertEquals(1204, ItemDraft(item.key, text = "😀".repeat(5204)).charactersOver)
        assertEquals(2, ItemDraft(item.key, text = at + "e\u0301").charactersOver)
        assertEquals(2, ItemDraft(item.key, text = "\u001C" + at + "\u001F").charactersOver)
    }

    @Test fun warningCannotBeBypassedByAChoiceOrAnOpenQuestion() {
        val question = item.copy(request = item.request.copy(kind = "question", options = emptyList()))
        for (request in listOf(item, question)) {
            for (choice in listOf(null, "go")) {
                val at = ItemDraft(request.key, choice, "a".repeat(4000))
                if (request == question || choice != null) assertNotNull(request.response(at))
                assertNull(request.response(at.copy(text = at.text + "a")))
            }
        }
        assertNull(question.response(ItemDraft(question.key, text = " \u0085\u00A0")))
    }
}
