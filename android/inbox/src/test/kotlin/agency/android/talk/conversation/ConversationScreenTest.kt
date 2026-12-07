package agency.android.talk.conversation

import agency.android.client.reading.Reading
import agency.android.client.talk.*
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import androidx.compose.runtime.*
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
class ConversationScreenTest {
    @get:Rule val compose = createComposeRule()
    private val words = TalkWords.forLanguage("en")
    private val entries = listOf(
        ConversationEntry("m", "2026-01-01T09:00:00Z", "message", "<b>My words</b>", state = "delivered"),
        ConversationEntry("r", "2026-01-01T09:01:00Z", "reply", "A reply", inReplyTo = listOf("m")),
        ConversationEntry("h", "2026-01-01T09:02:00Z", "held", "must not appear", inReplyTo = listOf("m")),
    )
    private val answer = Conversation("acme", "app", "App", "alice", "Alice", false, entries, readAt = "now")
    private fun show(state: ConversationState, visible: (Set<String>) -> Unit = {}) {
        compose.setContent { InboxTheme { ConversationScreen(state, {}, {}, visible, scrollToEnd = false) } }
    }

    @Test fun `first read and not yet read never claim an empty conversation`() {
        var state by mutableStateOf(ConversationState())
        compose.setContent { InboxTheme { ConversationScreen(state, {}, {}, {}) } }
        compose.onNodeWithText(words.text("reading")).assertExists()
        compose.onNodeWithText(words.text("nothingWritten")).assertDoesNotExist()
        compose.runOnIdle { state = state.copy(read = Reading.Complete(answer.copy(entries = emptyList(), readAt = null))) }
        compose.onNodeWithText(words.text("reading")).assertExists()
        compose.onNodeWithText(words.text("nothingWritten")).assertDoesNotExist()
        compose.runOnIdle { state = state.copy(read = Reading.Complete(answer.copy(entries = emptyList()))) }
        compose.onNodeWithText(words.text("nothingWritten")).assertExists()
    }

    @Test fun `authored text stays plain and held text is replaced by the app mark`() {
        show(ConversationState(read = Reading.Complete(answer)))
        compose.onNodeWithText("<b>My words</b>").assertExists()
        compose.onNodeWithText("A reply").assertExists()
        compose.onNodeWithText("must not appear").assertDoesNotExist()
        compose.onNodeWithTag("talk-held").assertExists()
        val first = compose.onNodeWithTag("talk-entry-m").fetchSemanticsNode().boundsInRoot.top
        val last = compose.onNodeWithTag("talk-entry-h").fetchSemanticsNode().boundsInRoot.top
        assertTrue(first < last)
        compose.onNode(hasSetTextAction()).assertDoesNotExist()
    }

    @Test fun `only visible row ends are reported and an inactive reader reports none`() {
        val long = (1..14).map { entries[1].copy(id = "r$it", text = "Reply $it\n".repeat(6)) }
        var active by mutableStateOf(true)
        var seen = emptySet<String>()
        compose.setContent { InboxTheme { ConversationScreen(
            ConversationState(read = Reading.Complete(answer.copy(entries = long))), {}, {},
            { seen = it }, active = active, scrollToEnd = false) } }
        compose.waitForIdle()
        compose.runOnIdle { assertTrue(seen.isNotEmpty()); assertFalse("r14" in seen); assertFalse("r1" in seen) }
        compose.onNodeWithTag("talk-thread").performScrollToIndex(7)
        compose.waitUntil { "r14" in seen }
        compose.runOnIdle { active = false }
        compose.waitForIdle()
        compose.runOnIdle { assertTrue(seen.isEmpty()) }
    }

    @Test fun `a first read that failed says so and never claims an empty conversation`() {
        show(ConversationState(read = Reading.Unreadable(listOf(agency.android.client.reading.Failure("READ"))),
            problem = ConversationProblem.READ))
        compose.onNodeWithText(words.text("readFailed")).assertExists()
        compose.onNodeWithText(words.text("nothingWritten")).assertDoesNotExist()
        compose.onNodeWithText(words.text("reading")).assertDoesNotExist()
    }

    @Test fun `reread failure retains entries and uses the shared last read sentence`() {
        show(ConversationState(read = Reading.Complete(answer), problem = ConversationProblem.READ))
        compose.onNodeWithText(words.text("conversation.readFailed")).assertExists()
        compose.onNodeWithText("A reply").assertExists()
        compose.onNodeWithContentDescription(words.text("retry")).assertIsEnabled()
    }

    @Test fun `not found has no entries and earlier reveals the folded rows`() {
        var state by mutableStateOf(ConversationState(read = Reading.Unreadable(listOf(agency.android.client.reading.Failure("NOT_FOUND"))), problem = ConversationProblem.NOT_FOUND))
        compose.setContent { InboxTheme { ConversationScreen(state, {}, {}, {}, scrollToEnd = false) } }
        compose.onNodeWithText(words.text("notFound")).assertExists()
        compose.onNodeWithTag("talk-thread").assertDoesNotExist()
        compose.runOnIdle { state = state.copy(problem = null,
            read = Reading.Complete(answer.copy(entries = (1..10).map { entries[1].copy(id = "r$it", text = "Reply $it") }))) }
        compose.onNodeWithTag("talk-entry-r1").assertDoesNotExist()
        compose.onNodeWithText(words.text("toFirst")).performClick()
        compose.onNodeWithTag("talk-entry-r1").assertIsDisplayed()
    }
}
