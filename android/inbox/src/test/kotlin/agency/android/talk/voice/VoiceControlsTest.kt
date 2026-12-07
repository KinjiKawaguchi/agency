package agency.android.talk.voice

import agency.android.client.talk.ConversationKey
import agency.android.inbox.InboxTheme
import agency.android.talk.TalkWords
import agency.android.talk.composer.*
import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.*
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** Criteria for #1857: voice has a pressed control and fixed notices, never a disabled text field. */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [35], qualifiers = "en-w390dp-h844dp")
class VoiceControlsTest {
    @get:Rule val compose = createComposeRule()

    @Test fun `microphone keeps its name while listening and off explains that it opens settings`() {
        val words = TalkWords.forLanguage("en")
        var listening by mutableStateOf(false)
        var off by mutableStateOf(false)
        var presses = 0
        compose.setContent { InboxTheme {
            VoiceButton(listening, true, off, words) { presses++; listening = !listening }
        } }
        compose.onNodeWithContentDescription("Voice input").assertIsOff().performClick().assertIsOn()
        compose.runOnIdle { assertEquals(1, presses); listening = false; off = true }
        compose.onNodeWithContentDescription("Voice input is off. This opens its settings.").assertIsOff().performClick()
        compose.runOnIdle { assertEquals(2, presses) }
    }

    @Test fun `English failures are notices while typing and Send stay usable`() = notices("en")
    @Test @Config(qualifiers = "ja-w390dp-h844dp")
    fun `Japanese failures are notices while typing and Send stay usable`() = notices("ja")

    private fun notices(language: String) {
        val words = TalkWords.forLanguage(language)
        var problem by mutableStateOf<VoiceProblem?>(VoiceProblem.MICROPHONE)
        var draft by mutableStateOf(MessageComposition(MessageScope("https://example.test", "alice",
            ConversationKey("acme", "app", "builder")), "Builder", MessageReadiness.READY, draft = "Ready"))
        var sends = 0
        compose.setContent { InboxTheme { Column {
            MessageComposer(draft, { draft = draft.edit(it) }, { sends++ })
            problem?.let { VoiceNotice(it, words) { problem = null } }
        } } }
        val expected = if (language == "ja") listOf(
            "マイクの使用が許可されていません。話すには、Android の設定でこのアプリに許可してください。入力は続けられます。",
            "音声認識サービスから応答がありませんでした。入力は続けられます。",
            "このアプリでは、この言語を認識できません。もう一方の言語を選ぶか、入力を続けてください。")
        else listOf("Microphone access is not allowed. Allow it for this app in Android settings to speak. You can keep typing.",
            "The speech recognition service did not answer. You can keep typing.",
            "This app cannot recognize this language here. Pick the other one, or keep typing.")
        for ((kind, text) in VoiceProblem.entries.take(3).zip(expected)) {
            compose.runOnIdle { problem = kind }
            compose.onNodeWithTag("voice-notice").assertExists()
            compose.onNodeWithText(text).assertExists()
            compose.onNodeWithTag("message-field").assertIsEnabled().performTextReplacement("Typed after failure")
            compose.onNodeWithContentDescription(words.text("icon.send")).assertIsEnabled().performClick()
        }
        compose.runOnIdle { assertEquals(3, sends) }
        compose.onNodeWithContentDescription(words.text("icon.close")).performClick()
        compose.onNodeWithTag("voice-notice").assertDoesNotExist()
    }

    @Test fun `interim text is separate from the draft and disappears when recognition ends`() {
        var partial by mutableStateOf<String?>("Words still being recognized")
        compose.setContent { InboxTheme { VoiceInterim(partial) } }
        compose.onNodeWithTag("voice-interim").assertTextContains("Words still being recognized")
        compose.runOnIdle { partial = null }
        compose.onNodeWithTag("voice-interim").assertDoesNotExist()
    }
}
