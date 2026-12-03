package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import androidx.compose.runtime.*
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Ignore
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@Ignore("#1857: draft-save failure presentation")
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class DraftSaveNoticeTest {
    @get:Rule val compose = createComposeRule()
    private val scope = MessageScope("https://example.test", "alice", ConversationKey("acme", "app", "builder"))
    private val english = "This draft is not kept in this app. If you close this screen, what you wrote is lost."
    private val japanese = "下書きをこのアプリに残せていません。この画面を閉じると、書いた内容は消えます。"

    @Test fun `English failed draft write is quiet and never prevents sending`() = failureAndRecovery("en", english)

    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese failed draft write is quiet and never prevents sending`() = failureAndRecovery("ja", japanese)

    private fun failureAndRecovery(language: String, notice: String) {
        val words = TalkWords.forLanguage(language)
        var state by mutableStateOf(MessageComposition(scope, "App", MessageReadiness.READY).edit("A message"))
        var failed by mutableStateOf(true)
        var sends = 0
        var edits = 0
        compose.setContent { InboxTheme {
            MessageComposer(state, { state = state.edit(it); edits++ }, { sends++ }, draftSaveFailed = failed)
        } }
        val line = compose.onNodeWithText(notice)
        line.assertExists().assert(SemanticsMatcher.expectValue(SemanticsProperties.LiveRegion, LiveRegionMode.Polite))
        assertTrue(line.fetchSemanticsNode().boundsInRoot.top >=
            compose.onNodeWithTag("message-field").fetchSemanticsNode().boundsInRoot.bottom)
        compose.onNodeWithContentDescription(words.text("icon.send")).assertIsEnabled().performClick()
        compose.runOnIdle { assertEquals(1, sends) }
        compose.onNodeWithText(words.text("retry")).assertDoesNotExist()
        compose.onNodeWithTag("message-field").performTextReplacement("")
        line.assertDoesNotExist()
        compose.onNodeWithTag("message-field").performTextReplacement("A revised message")
        line.assertExists()
        compose.runOnIdle { assertEquals(2, edits); failed = false }
        line.assertDoesNotExist()
        compose.onNodeWithTag("message-field").assertTextContains("A revised message")
        compose.onNodeWithContentDescription(words.text("icon.send")).assertIsEnabled()
    }

    @Test fun `English does not claim a failed draft was kept`() = noKeptClaim("en", english, "What you wrote is kept.")

    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese does not claim a failed draft was kept`() = noKeptClaim("ja", japanese, "書いた内容は残してあります。")

    private fun noKeptClaim(language: String, notice: String, claim: String) {
        val words = TalkWords.forLanguage(language)
        val ready = MessageComposition(scope, "App", MessageReadiness.READY).edit("A message")
        var state by mutableStateOf(ready)
        var failed by mutableStateOf(true)
        compose.setContent { InboxTheme { MessageComposer(state, {}, {}, draftSaveFailed = failed) } }
        val cases = listOf(
            ready.copy(problem = MessageProblem.SIGNING) to "composer.signingFailed",
            ready.copy(readiness = MessageReadiness.SIGN_IN) to "composer.signIn",
            ready.copy(readiness = MessageReadiness.NOT_ADDED) to "composer.cannotAdd",
            ready.copy(readiness = MessageReadiness.UNAVAILABLE) to "composer.unavailable",
        )
        for ((next, key) in cases) {
            compose.runOnIdle { state = next; failed = true }
            compose.onNodeWithText(notice).assertExists()
            compose.onNodeWithText(claim, substring = true).assertDoesNotExist()
            compose.onNodeWithText(words.text(key).replace(claim, "").replace("  ", " ").trim()).assertExists()
            compose.runOnIdle { failed = false }
            compose.onNodeWithText(notice).assertDoesNotExist()
            compose.onNodeWithText(words.text(key)).assertExists()
        }
    }
}
