package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import androidx.compose.runtime.*
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
@org.junit.Ignore("#1857")
class DraftReadNoticeTest {
    @get:Rule val compose = createComposeRule()
    private val scope = MessageScope("https://example.test", "alice", ConversationKey("acme", "app", "builder"))

    @Test fun `English unreadable draft is quiet and does not block editing or sending`() = recovery("en",
        "The draft kept in this app could not be read. Writing a new one replaces it.")

    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese unreadable draft is quiet and does not block editing or sending`() = recovery("ja",
        "このアプリに残した下書きを読めませんでした。新しく書くと、置き換わります。")

    private fun recovery(language: String, notice: String) {
        val words = TalkWords.forLanguage(language)
        var state by mutableStateOf(MessageComposition(scope, "App", MessageReadiness.READY))
        var unreadable by mutableStateOf(false)
        var failedWrite by mutableStateOf(false)
        compose.setContent { InboxTheme {
            MessageComposer(state, { state = state.edit(it) }, {}, draftUnreadable = unreadable, draftSaveFailed = failedWrite)
        } }
        val line = compose.onNodeWithText(notice)
        line.assertDoesNotExist() // Nothing was stored.
        compose.runOnIdle { unreadable = true }
        line.assertExists().assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
        val field = compose.onNodeWithTag("message-field")
        field.assertIsEnabled()
        check(line.fetchSemanticsNode().boundsInRoot.top >= field.fetchSemanticsNode().boundsInRoot.bottom)
        compose.onNodeWithText(words.text("retry")).assertDoesNotExist()
        field.performTextReplacement("New message")
        line.assertDoesNotExist()
        val send = compose.onNodeWithContentDescription(words.text("icon.send"))
        send.assertIsEnabled()
        compose.runOnIdle { failedWrite = true }
        line.assertDoesNotExist()
        compose.onNodeWithText(words.text("composer.draftNotKept")).assertExists()
        send.assertIsEnabled()
        field.performTextReplacement("")
        line.assertExists()
        compose.onNodeWithText(words.text("composer.draftNotKept")).assertDoesNotExist()
        field.performTextReplacement("First good write")
        compose.runOnIdle { unreadable = false; failedWrite = false }
        send.assertIsEnabled()
        field.performTextReplacement("")
        line.assertDoesNotExist() // A successful replacement retired the unreadable state.
    }
}
