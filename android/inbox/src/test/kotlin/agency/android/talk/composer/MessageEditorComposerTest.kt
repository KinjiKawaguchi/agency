package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxTheme
import agency.android.talk.voice.VoiceLanguage
import androidx.compose.runtime.*
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #1857: the field and speech adapter share exactly one cursor owner. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class MessageEditorComposerTest {
    @get:Rule val compose = createComposeRule()
    private fun ready() = MessageComposition(MessageScope("https://example.test", "alice",
        ConversationKey("acme", "app", "builder")), "Builder", MessageReadiness.READY,
        draft = "Please the build", session = "editor-session")

    @Test fun `field selection is the recognition cursor and final speech never presses Send`() {
        var state by mutableStateOf(ready())
        val editor = MessageEditor(state)
        var sends = 0
        compose.setContent { InboxTheme {
            MessageComposer(state, { state = state.edit(it) }, { sends++ }, fieldEditor = editor)
        } }
        compose.onNodeWithTag("message-field").performTextInputSelection(TextRange(6))
        compose.runOnIdle {
            val lease = requireNotNull(editor.lease(state))
            assertEquals(6, lease.cursor)
            assertTrue(editor.insert(lease, state, "check", VoiceLanguage.ENGLISH) { state = state.edit(it) })
            assertEquals(0, sends)
        }
        compose.onNodeWithTag("message-field").assertTextContains("Please check the build")
        compose.runOnIdle { assertEquals(TextRange(12), editor.field(state).selection) }
        compose.onNodeWithContentDescription("Send").assertIsEnabled().performClick()
        compose.runOnIdle { assertEquals(1, sends) }
    }

    @Test fun `typing and external restoration replace the shared field and its speech lease`() {
        var state by mutableStateOf(ready())
        val editor = MessageEditor(state)
        compose.setContent { InboxTheme {
            MessageComposer(state, { state = state.edit(it) }, {}, fieldEditor = editor)
        } }
        var old: MessageEditorLease? = null
        compose.runOnIdle { old = requireNotNull(editor.lease(state)) }
        compose.onNodeWithTag("message-field").performTextReplacement("Typed instead")
        compose.runOnIdle {
            assertEquals("Typed instead", editor.field(state).text)
            assertFalse(editor.insert(requireNotNull(old), state, "late", VoiceLanguage.ENGLISH) { fail("Stale write") })
            state = state.edit("Restored words")
        }
        compose.onNodeWithTag("message-field").assertTextContains("Restored words")
        compose.runOnIdle {
            assertEquals(TextFieldValue("Restored words", TextRange(14)), editor.field(state))
        }
    }
}
