package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.Enrollment
import agency.android.client.talk.ConversationKey
import agency.android.client.talk.Conversations
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWorkspace
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.junit4.StateRestorationTester
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.coroutines.EmptyCoroutineContext
import kotlinx.coroutines.Dispatchers
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class HostTalkScreenTest {
    @get:Rule val compose = createComposeRule()

    @Test fun `host talk navigation opens the read only list and disconnect removes it`() {
        TalkTestNode().use { server ->
            val reads = ReadThreads(server.client()); val fake = FakeNode()
            val node = object : HomeNode by fake, ConversationHomeNode {
                override fun conversations(): Conversations = reads
            }
            val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
            compose.setContent { InboxTheme { HostScreen(model) } }
            compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
            compose.onNodeWithText("Talk").performClick()
            compose.waitForIdle()
            compose.runOnIdle { assertNotEquals(agency.android.client.reading.Reading.Loading, model.talk.state.value.session) }
            compose.onNodeWithText("Agents").assertExists()
            // The talk reads run where the model's reads run, never on a thread of their own.
            assertTrue(reads.threads.isNotEmpty())
            assertEquals(listOf(Thread.currentThread()), reads.threads.distinct())
            compose.onNodeWithText("Make a key?").assertDoesNotExist()
            compose.onNodeWithText("Inbox").performClick()
            compose.onNodeWithText("Make a key?").assertExists()
            compose.onNodeWithText("Talk").performClick()
            compose.runOnIdle { model.disconnect() }
            compose.onNodeWithText("Agency").assertExists()
            compose.onNodeWithText("Talk").assertDoesNotExist()
        }
    }

    @Test fun `an open conversation reads where the workspace is told to`() {
        TalkTestNode().use { server ->
            val reads = ReadThreads(server.client())
            compose.setContent { InboxTheme {
                TalkWorkspace(reads, ConversationKey("acme", "app", "writer"), {}, {}, reads = EmptyCoroutineContext)
            } }
            compose.waitUntil(5_000) { reads.conversations.isNotEmpty() }
            compose.waitForIdle()
            assertEquals(listOf(Thread.currentThread()), (reads.threads + reads.conversations).distinct())
        }
    }

    @Test fun `search words are absent from saved state after recreation`() {
        TalkTestNode().use { server ->
            val client = server.client()
            val restoration = StateRestorationTester(compose)
            // The test rule's dispatcher goes on where a read returns: on Dispatchers.IO the session's answer, and the
            // recomposition it starts, would run on a worker beside the main thread's measure.
            restoration.setContent { InboxTheme { TalkWorkspace(client, null, {}, {}, reads = EmptyCoroutineContext) } }
            compose.waitUntil(5_000) { compose.onAllNodesWithTag("talk-skeleton").fetchSemanticsNodes().isEmpty() }
            compose.onNodeWithContentDescription("Search").performClick()
            compose.onNode(hasSetTextAction()).performTextInput("private search words")
            compose.onNode(hasSetTextAction()).assertTextContains("private search words")
            // The search has its answer before the recreation, so no read of it is still on its way.
            compose.waitUntil(5_000) { compose.onAllNodesWithText("No agent matches.").fetchSemanticsNodes().isNotEmpty() }
            restoration.emulateSavedInstanceStateRestore()
            // The recreated list has its answer, and the empty line is drawn only for a list asked with no query.
            compose.waitUntil(5_000) {
                compose.onAllNodesWithText("No agent of your teams", substring = true).fetchSemanticsNodes().isNotEmpty()
            }
            compose.onNodeWithText("private search words", substring = true).assertDoesNotExist()
        }
    }

    /** Records the thread each read runs on. */
    private class ReadThreads(private val client: Conversations) : Conversations by client {
        val threads = CopyOnWriteArrayList<Thread>()
        val conversations = CopyOnWriteArrayList<Thread>()
        override fun list() = run { threads += Thread.currentThread(); client.list() }
        override fun conversation(key: ConversationKey) =
            run { conversations += Thread.currentThread(); client.conversation(key) }
    }

}
