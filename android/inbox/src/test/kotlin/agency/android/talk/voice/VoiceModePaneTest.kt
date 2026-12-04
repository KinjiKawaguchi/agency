package agency.android.talk.voice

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
class VoiceModePaneTest {
    @get:Rule val compose = createComposeRule()

    @Test fun `each language explicitly selects service before agreeing in English and Japanese`() {
        var choices by mutableStateOf(VoiceChoices())
        var ui by mutableStateOf("en")
        compose.setContent { InboxTheme { VoiceSettingsPane(choices, VoiceAvailability.BOTH,
            TalkWords.forLanguage(ui), ui, { choices = choices.copy(enabled = it) },
            { choices = choices.copy(language = it) }, { choices = choices.agree(it, "example.speech") }, {},
            onMode = { choices = choices.choose(choices.spokenLanguage(ui), it) }, service = VoiceService("example.speech")) } }
        for (language in listOf("en", "ja")) {
            compose.runOnIdle { ui = language; choices = VoiceChoices() }
            val local = if (ui == "ja") "この Android の中" else "On this Android device"
            val service = if (ui == "ja") "標準の音声認識サービス" else "Default speech recognition service"
            val agree = if (ui == "ja") "同意する" else "Agree"
            compose.onNodeWithText(if (ui == "ja") "文字にする方法" else "How speech is turned into text").assertExists()
            compose.onNodeWithText(local).assertIsSelected()
            compose.onNodeWithText(agree).assertDoesNotExist()
            compose.onNodeWithText(service).performScrollTo().performClick().assertIsSelected()
            compose.runOnIdle { assertFalse(choices.consented(choices.spokenLanguage(ui), "example.speech")) }
            compose.onNodeWithText(agree).performScrollTo().performClick()
            compose.onNodeWithText(if (ui == "ja") "English" else "日本語").performScrollTo().performClick()
            compose.onNodeWithText(local).assertIsSelected()
            compose.onNodeWithText(agree).assertDoesNotExist()
            compose.onNodeWithText(if (ui == "ja") "日本語" else "English").performClick()
            compose.onNodeWithText(service).assertIsSelected()
            compose.onNodeWithText(agree).assertDoesNotExist()
        }
    }

    @Test fun `one missing mode keeps both choices usable and explains only that mode without switching`() {
        var choices by mutableStateOf(VoiceChoices())
        var availability by mutableStateOf(VoiceAvailability.SERVICE)
        var ui by mutableStateOf("en")
        var modeCalls = 0
        compose.setContent { InboxTheme { VoiceSettingsPane(choices, availability, TalkWords.forLanguage(ui), ui,
            {}, {}, {}, {}, onMode = { modeCalls++; choices = choices.choose(choices.spokenLanguage(ui), it) }, service = VoiceService("example.speech")) } }
        for (language in listOf("en", "ja")) {
            compose.runOnIdle { ui = language; choices = VoiceChoices(); availability = VoiceAvailability.SERVICE }
            compose.onNodeWithText(if (ui == "ja") "この Android の中では、話した言葉を文字にできません。"
                else "This Android device cannot turn speech into text itself.").assertExists()
            compose.onNodeWithText(TalkWords.forLanguage(ui).text("voice.unavailable")).assertDoesNotExist()
            val service = if (ui == "ja") "標準の音声認識サービス" else "Default speech recognition service"
            compose.onNodeWithText(service).performScrollTo().performClick()
            compose.runOnIdle { availability = VoiceAvailability.LOCAL }
            compose.onNodeWithText(service).assertIsSelected().assertIsEnabled()
            compose.onNodeWithText(if (ui == "ja") "標準の音声認識サービスは、いま使えません。入力は続けられます。"
                else "The default speech recognition service is not available. You can keep typing.").assertExists()
            compose.onNodeWithText(TalkWords.forLanguage(ui).text("voice.unavailable")).assertDoesNotExist()
        }
        compose.runOnIdle { assertEquals(2, modeCalls) }
    }
}
