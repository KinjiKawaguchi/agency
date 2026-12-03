package agency.android.talk.composer

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class DraftReadClaimsTest {
    @get:Rule val compose = createComposeRule()
    @Test fun `English never claims an unreadable draft was kept`() = checkClaims("en")
    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese never claims an unreadable draft was kept`() = checkClaims("ja")

    private fun checkClaims(language: String) {
        val words = TalkWords.forLanguage(language)
        val scope = MessageScope("https://example.test", "alice", ConversationKey("acme", "app", "builder"))
        var state by mutableStateOf(MessageComposition(scope, "App", MessageReadiness.SIGN_IN))
        compose.setContent { InboxTheme { MessageComposer(state, {}, {}, draftUnreadable = true) } }
        for (readiness in listOf(MessageReadiness.SIGN_IN, MessageReadiness.NOT_ADDED, MessageReadiness.UNAVAILABLE)) {
            for (text in listOf("", "A new draft")) {
                compose.runOnIdle { state = state.copy(readiness = readiness).edit(text) }
                compose.onNodeWithText(words.text("composer.draftKeptClaim"), substring = true).assertDoesNotExist()
            }
        }
    }
}
