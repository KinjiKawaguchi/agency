package agency.android.app.talk.host

import agency.android.client.talk.*
import agency.android.talk.TalkWords
import androidx.compose.ui.test.*
import kotlinx.coroutines.CompletableDeferred
import org.junit.Assert.*
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** A message sent from the composer is on the screen from the moment it is signed to the moment the node's own copy takes its place. */
@OptIn(ExperimentalTestApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class SentMessageStaysScreenTest : MessageHostScreenSupport() {
    private val words = TalkWords.forLanguage("en")
    private val sent = "Please check 日本語 😀"

    private fun inThread() = hasAnyAncestor(hasTestTag("talk-thread"))
    private fun written() = compose.onAllNodes(hasText(sent) and inThread())
    private fun marked() = compose.onAllNodes(hasText(words.text("host.sending")) and inThread())

    private fun writeAndSend() {
        compose.onNodeWithTag("message-field").performTextInput(sent)
        compose.waitUntil(5_000) {
            compose.onAllNodes(hasContentDescription(words.text("icon.send")) and isEnabled()).fetchSemanticsNodes().isNotEmpty()
        }
        compose.onNodeWithContentDescription(words.text("icon.send")).performClick()
    }

    private fun nodesCopy(state: String) = ConversationEntry("0123456789abcdef0123456789abcdef", "2026-12-04T00:00:00Z", "message", sent, state)

    @Test fun staysFromTheSendToTheNodesCopyAndIsReplacedByIt() {
        sendGate = CompletableDeferred()
        show(null)
        writeAndSend()
        compose.waitUntil(5_000) { posts == 1 }
        // The node has not answered: the words are in the conversation, said to be on their way, and the box is empty.
        written().assertCountEquals(1)
        marked().assertCountEquals(1)
        compose.onNode(hasTestTag("message-field") and hasText(sent)).assertDoesNotExist()
        // The node took it, and the conversation that would hold it has not been read: it is still there, still on its way.
        sendGate?.complete(Unit)
        compose.waitUntil(5_000) { store.read(f.scope).entries.isEmpty() }
        written().assertCountEquals(1)
        marked().assertCountEquals(1)
        // A read that holds other entries and not this message does not let it go.
        compose.runOnIdle { heard = heard.copy(entries = listOf(ConversationEntry("r-1", "2026-12-04T00:00:00Z", "reply", "Working on it."))) }
        compose.waitForIdle()
        assertEquals(1, compose.runOnIdle { host!!.taken.value.size })
        written().assertCountEquals(1)
        marked().assertCountEquals(1)
        // The node's copy is read: the same words once, in the place of the shown ones, said as the node says them, and nothing says it is being sent.
        compose.runOnIdle { heard = heard.copy(entries = heard.entries + nodesCopy("queued")) }
        compose.waitUntil(5_000) { marked().fetchSemanticsNodes().isEmpty() }
        written().assertCountEquals(1)
        compose.onNode(hasText(words.text("message.queued", "label" to "Research agent")) and inThread()).assertExists()
        compose.waitUntil(5_000) { host!!.taken.value.isEmpty() }
    }

    @Test fun staysWithWhyItDidNotGoAndCanBeWrittenAgain() {
        sendResult = MessageSendResult.Refused(403)
        show(null)
        writeAndSend()
        compose.waitUntil(5_000) { posts == 1 }
        compose.onNode(hasText(words.text("host.refused")) and inThread()).assertExists()
        written().assertCountEquals(1)
        marked().assertCountEquals(0)
        compose.onNode(hasTestTag("message-field") and hasText(sent)).assertDoesNotExist()
        // Writing it again puts the words back in the box, and the conversation no longer holds the message that did not go.
        compose.onNodeWithText(words.text("host.sendAgain")).performClick()
        compose.onNodeWithTag("message-field").assertTextContains(sent)
        written().assertCountEquals(0)
        assertEquals(1, posts)
    }
}
