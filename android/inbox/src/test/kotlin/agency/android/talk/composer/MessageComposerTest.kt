package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import androidx.compose.runtime.*
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@OptIn(ExperimentalTestApi::class)
class MessageComposerTest {
    @get:Rule val compose = createComposeRule()
    private val words = TalkWords.forLanguage("en")
    private val scope = MessageScope("https://example.test", "alice", ConversationKey("acme", "app", "builder"))
    private fun ready() = MessageComposition(scope, "App builder", MessageReadiness.READY).edit("First message")

    @Test fun `send freezes text while the field stays editable and newer words stay after retention`() {
        var state by mutableStateOf(ready())
        var submitted: MessageSubmission? = null
        compose.setContent { InboxTheme { MessageComposer(state, { state = state.edit(it) }, {
            val step = state.begin(); state = step.state; submitted = step.submission
        }) } }
        compose.onNodeWithContentDescription("Send").performClick().assertIsNotEnabled()
        compose.onNodeWithText("Signing…").assertExists()
        compose.onNodeWithTag("message-field").assertIsEnabled().performTextReplacement("A later draft")
        compose.runOnIdle {
            assertEquals("First message", submitted?.text)
            assertEquals(scope, submitted?.scope)
            state = state.complete(requireNotNull(submitted), MessageCompletion.KEPT)
        }
        compose.onNodeWithTag("message-field").assertTextContains("A later draft")
        compose.onNodeWithText("Signing…").assertDoesNotExist()
        compose.onNodeWithContentDescription("Send").assertIsEnabled()
    }

    @Test fun `custody is a note and only readiness or invalid text prevents signing`() {
        var state by mutableStateOf(ready())
        var sends = 0
        compose.setContent { InboxTheme { MessageComposer(state, { state = state.edit(it) }, { sends++ },
            custodyNote = words.text("composer.custodyOff")) } }
        compose.onNodeWithText(words.text("composer.custodyOff")).assertExists()
        compose.onNodeWithContentDescription("Send").assertIsEnabled().performClick()
        compose.runOnIdle { assertEquals(1, sends) }
        for (readiness in MessageReadiness.entries.filter { it != MessageReadiness.READY }) {
            compose.runOnIdle { state = state.copy(readiness = readiness) }
            compose.onNodeWithContentDescription("Send").assertIsNotEnabled()
            compose.onNodeWithTag("message-field").assertIsEnabled()
        }
        compose.runOnIdle { state = state.copy(readiness = MessageReadiness.READY).edit("a\u0000b") }
        compose.onNodeWithText(words.text("composer.hidden")).assertExists()
        compose.onNodeWithContentDescription("Send").assertIsNotEnabled()
    }

    @Test fun `cancel is silent and failures keep the field with only agreed fixed words`() {
        var state by mutableStateOf(ready())
        compose.setContent { InboxTheme { MessageComposer(state, { state = state.edit(it) }, {}) } }
        for ((completion, key) in listOf(MessageCompletion.SIGNING_FAILED to "composer.signingFailed",
            MessageCompletion.KEEPING_FAILED to "composer.keepingFailed", MessageCompletion.SIGN_IN to "composer.signIn")) {
            compose.runOnIdle {
                val step = ready().begin()
                state = step.state.complete(requireNotNull(step.submission), completion)
            }
            compose.onNodeWithText(words.text(key)).assertExists()
            compose.onNodeWithTag("message-field").assertTextContains("First message")
        }
        compose.runOnIdle {
            val step = ready().begin()
            state = step.state.complete(requireNotNull(step.submission), MessageCompletion.CANCELLED)
        }
        compose.onNodeWithText(words.text("composer.signIn")).assertDoesNotExist()
        compose.onNodeWithContentDescription("Send").assertIsEnabled()
    }

    @Test fun `hardware shortcut submits once while plain enter keeps writing`() {
        var state by mutableStateOf(ready())
        var sends = 0
        compose.setContent { InboxTheme { MessageComposer(state, { state = state.edit(it) }, {
            sends++; state = state.begin().state
        }) } }
        compose.onNodeWithTag("message-field").performClick().performKeyInput { pressKey(Key.Enter) }
        compose.runOnIdle { assertEquals(0, sends) }
        compose.onNodeWithTag("message-field").performKeyInput {
            keyDown(Key.CtrlLeft); pressKey(Key.Enter); keyUp(Key.CtrlLeft)
        }
        compose.runOnIdle { assertEquals(1, sends) }
        compose.onNodeWithTag("message-field").performKeyInput {
            keyDown(Key.CtrlLeft); pressKey(Key.Enter); keyUp(Key.CtrlLeft)
        }
        compose.runOnIdle { assertEquals(1, sends) }
    }

    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese limit counts scalars and the shared words are shown`() {
        var state by mutableStateOf(ready().edit("😀".repeat(3599)))
        compose.setContent { InboxTheme { MessageComposer(state, { state = state.edit(it) }, {}) } }
        compose.onNodeWithText("3,599 / 4,000").assertDoesNotExist()
        compose.runOnIdle { state = state.edit("😀".repeat(3600)) }
        compose.onNodeWithText("3,600 / 4,000").assertExists()
        compose.onNodeWithContentDescription("送る").assertIsEnabled()
        compose.runOnIdle { state = state.edit("😀".repeat(4001)) }
        compose.onNodeWithText("4,001 / 4,000").assertExists()
        compose.onNodeWithText("メッセージは 4,000 文字までです。").assertExists()
        compose.onNodeWithContentDescription("送る").assertIsNotEnabled()
    }
}
