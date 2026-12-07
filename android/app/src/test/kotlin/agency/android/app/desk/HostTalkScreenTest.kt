package agency.android.app.desk

import agency.android.app.*
import agency.android.app.admission.*
import agency.android.app.enrollment.Enrollment
import agency.android.client.talk.ConversationClient
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWorkspace
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.ui.test.junit4.StateRestorationTester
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
            val client = server.client(); val fake = FakeNode()
            val node = object : HomeNode by fake, ConversationHomeNode {
                override fun conversations(): ConversationClient = client
            }
            val model = HostModel(Admission { node }, Enrollment(FakeKeys()), Dispatchers.Main)
            compose.setContent { InboxTheme { HostScreen(model) } }
            compose.runOnIdle { model.connect("http://127.0.0.1:4700") }
            compose.onNodeWithText("Talk").performClick()
            compose.waitForIdle()
            compose.runOnIdle { assertNotEquals(agency.android.client.reading.Reading.Loading, model.talk.state.value.session) }
            compose.onNodeWithText("Agents").assertExists()
            compose.onNodeWithText("Make a key?").assertDoesNotExist()
            compose.onNodeWithText("Inbox").performClick()
            compose.onNodeWithText("Make a key?").assertExists()
            compose.onNodeWithText("Talk").performClick()
            compose.runOnIdle { model.disconnect() }
            compose.onNodeWithText("Agency").assertExists()
            compose.onNodeWithText("Talk").assertDoesNotExist()
        }
    }

    @Test fun `search words are absent from saved state after recreation`() {
        TalkTestNode().use { server ->
            val client = server.client()
            val restoration = StateRestorationTester(compose)
            restoration.setContent { InboxTheme { TalkWorkspace(client, null, {}, {}) } }
            compose.waitUntil(5_000) { compose.onAllNodesWithTag("talk-skeleton").fetchSemanticsNodes().isEmpty() }
            compose.onNodeWithContentDescription("Search").performClick()
            compose.onNode(hasSetTextAction()).performTextInput("private search words")
            compose.onNode(hasSetTextAction()).assertTextContains("private search words")
            restoration.emulateSavedInstanceStateRestore()
            compose.waitForIdle()
            compose.onNodeWithText("private search words", substring = true).assertDoesNotExist()
        }
    }
}
