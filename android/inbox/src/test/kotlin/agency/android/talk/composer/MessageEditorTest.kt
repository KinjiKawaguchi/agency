package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import agency.android.talk.voice.VoiceLanguage
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import org.junit.Assert.*
import org.junit.Test

/** Criteria for #1857: final speech belongs to the unchanged field that started listening. */
class MessageEditorTest {
    private fun ready() = MessageComposition(MessageScope("https://example.test", "alice",
        ConversationKey("acme", "app", "builder")), "Builder", MessageReadiness.READY,
        draft = "Please the build", session = "editor-session")

    @Test fun `final speech enters at the cursor once and only writes the draft`() {
        var current = ready()
        val editor = MessageEditor(current)
        var writes = emptyList<String>()
        val write: (String) -> Unit = { writes = writes + it; current = current.edit(it) }
        editor.edit(TextFieldValue(current.draft, TextRange(6)), write)
        assertTrue(writes.isEmpty())
        val lease = requireNotNull(editor.lease(current))
        assertTrue(editor.insert(lease, current, " check ", VoiceLanguage.ENGLISH, write))
        assertEquals(listOf("Please check the build"), writes)
        assertEquals(TextRange(12), editor.field(current).selection)
        assertNull(current.submission)
        assertFalse(editor.insert(lease, current, "again", VoiceLanguage.ENGLISH, write))
        assertEquals(1, writes.size)
    }

    @Test fun `text cursor selection and IME changes retire a lease even when changed back`() {
        val current = ready()
        val original = TextFieldValue(current.draft, TextRange(6))
        val changes = listOf(original.copy(text = "Newer words"), original.copy(selection = TextRange(7)),
            original.copy(selection = TextRange(2, 6)), original.copy(composition = TextRange(0, 6)))
        for (changed in changes) {
            val editor = MessageEditor(current)
            editor.edit(original) {}
            val lease = requireNotNull(editor.lease(current))
            editor.edit(changed) {}
            editor.edit(original) {}
            assertFalse(editor.insert(lease, current, "late", VoiceLanguage.ENGLISH) { fail("Stale write") })
            assertEquals(original, editor.field(current))
        }
    }

    @Test fun `external draft revision identity and restoration are checked before another render`() {
        val current = ready()
        val changed = listOf(current.edit("Other words"), current.copy(revision = 2), current.copy(session = "new"),
            current.copy(scope = current.scope.copy(home = "https://other.example.test")),
            current.copy(scope = current.scope.copy(account = "bob")),
            current.copy(scope = current.scope.copy(conversation = ConversationKey("other", "app", "builder"))),
            current.copy(scope = current.scope.copy(conversation = ConversationKey("acme", "other", "builder"))),
            current.copy(scope = current.scope.copy(conversation = ConversationKey("acme", "app", "other"))),
            current.copy(draft = "Restored", revision = 0))
        for (next in changed) {
            val editor = MessageEditor(current)
            val lease = requireNotNull(editor.lease(current))
            assertFalse(editor.insert(lease, next, "late", VoiceLanguage.ENGLISH) { fail("Stale write") })
            assertEquals(next.draft, editor.field(next).text)
        }
    }

    @Test fun `one field never accepts another field's lease`() {
        val current = ready()
        val first = MessageEditor(current)
        val second = MessageEditor(current)
        val lease = requireNotNull(first.lease(current))
        assertFalse(second.insert(lease, current, "wrong", VoiceLanguage.ENGLISH) { fail("Wrong field") })
    }

    @Test fun `IME composition has no lease and readiness changes preserve the cursor`() {
        val current = ready()
        val editor = MessageEditor(current)
        val field = TextFieldValue(current.draft, TextRange(6), TextRange(0, 6))
        editor.edit(field) { fail("Selection is not a draft write") }
        assertNull(editor.lease(current))
        assertEquals(field, editor.field(current.copy(readiness = MessageReadiness.READING)))
        editor.edit(field.copy(composition = null)) {}
        assertNotNull(editor.lease(current))
    }

    @Test fun `blank final text changes nothing and callback reentry cannot insert twice`() {
        val current = ready()
        val editor = MessageEditor(current)
        val blank = requireNotNull(editor.lease(current))
        assertFalse(editor.insert(blank, current, " \n\t", VoiceLanguage.ENGLISH) { fail("Blank write") })
        val lease = requireNotNull(editor.lease(current))
        var writes = 0
        assertTrue(editor.insert(lease, current, "once", VoiceLanguage.ENGLISH) {
            writes++
            assertFalse(editor.insert(lease, current, "twice", VoiceLanguage.ENGLISH) { fail("Reentrant write") })
        })
        assertEquals(1, writes)
    }

    @Test fun `typed words reach persistence once while selection-only changes do not`() {
        var current = ready()
        val editor = MessageEditor(current)
        var writes = emptyList<String>()
        val write: (String) -> Unit = { writes = writes + it; current = current.edit(it) }
        val typed = TextFieldValue("New draft", TextRange(3))
        editor.edit(typed, write)
        assertEquals(typed, editor.field(current))
        editor.edit(typed, write)
        editor.edit(typed.copy(selection = TextRange(2, 4)), write)
        assertEquals(listOf("New draft"), writes)
        assertEquals(TextRange(2, 4), editor.field(current).selection)
        val next = current.edit("A restored draft")
        assertEquals(TextFieldValue(next.draft, TextRange(next.draft.length)), editor.field(next))
    }

    @Test fun `generated field edits preserve suffix and cursor for both languages`() {
        val starts = listOf("", "a", "a ", "日本語", "😀")
        val ends = listOf("", " tail", "。", "😀")
        val phrases = listOf("word", "日本語", "😀", "<send>")
        for (language in VoiceLanguage.entries) for (left in starts) for (right in ends) for (phrase in phrases) {
            var current = ready().copy(draft = left + right)
            val editor = MessageEditor(current)
            editor.edit(TextFieldValue(current.draft, TextRange(left.length))) {}
            val lease = requireNotNull(editor.lease(current))
            val gap = if (language == VoiceLanguage.ENGLISH && left in listOf("a", "日本語", "😀")) " " else ""
            assertTrue(editor.insert(lease, current, " $phrase ", language) { current = current.edit(it) })
            assertEquals(left + gap + phrase + right, current.draft)
            assertEquals(TextRange(left.length + gap.length + phrase.length), editor.field(current).selection)
            assertNull(current.submission)
        }
    }
}
