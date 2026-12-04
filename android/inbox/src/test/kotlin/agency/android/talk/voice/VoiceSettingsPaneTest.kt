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
class VoiceSettingsPaneTest {
    private fun serviceChoices() = VoiceChoices(japaneseMode = VoiceMode.SERVICE, englishMode = VoiceMode.SERVICE)

    @get:Rule val compose = createComposeRule()

    @Test fun `the single voice pane changes language and agrees only on an explicit press`() {
        var choices by mutableStateOf(serviceChoices())
        var language by mutableStateOf("en")
        var closes = 0
        compose.setContent { InboxTheme { VoiceSettingsPane(choices, VoiceAvailability.SERVICE, TalkWords.forLanguage(language),
            language, { choices = choices.copy(enabled = it) }, { choices = choices.copy(language = it) },
            { choices = choices.agree(it, "example.speech") }, { closes++ }, service = VoiceService("example.speech")) } }
        for (ui in listOf("en", "ja")) {
            compose.runOnIdle { language = ui; choices = serviceChoices() }
            val agree = if (ui == "ja") "同意する" else "Agree"
            compose.runOnIdle { assertFalse(choices.englishConsent); assertFalse(choices.japaneseConsent) }
            compose.onNodeWithText(agree).performScrollTo().performClick()
            compose.runOnIdle { assertTrue(choices.consented(choices.spokenLanguage(ui), "example.speech")) }
            compose.onNodeWithText(agree).assertDoesNotExist()
            compose.onNodeWithText(if (ui == "ja") "English" else "日本語").performScrollTo().performClick()
            compose.onNodeWithText(agree).assertExists()
            compose.onNodeWithTag("voice-enabled").performScrollTo().performClick().assertIsOff()
            compose.onNodeWithText(agree).assertDoesNotExist()
            compose.onNodeWithTag("voice-consent").assertDoesNotExist()
            compose.onNodeWithText("English").assertDoesNotExist()
            compose.onNodeWithContentDescription(if (ui == "ja") "閉じる" else "Close").performClick()
        }
        compose.runOnIdle { assertEquals(2, closes) }
    }

    @Test fun `local checking and unavailable have their own sentences and no agreement action`() {
        var availability by mutableStateOf(VoiceAvailability.CHECKING)
        var language by mutableStateOf("en")
        compose.setContent { InboxTheme { VoiceSettingsPane(VoiceChoices(), availability, TalkWords.forLanguage(language),
            language, {}, {}, { error("No consent may be synthesized") }, {}) } }
        for (ui in listOf("en", "ja")) {
            compose.runOnIdle { language = ui }
            for ((state, key) in listOf(VoiceAvailability.CHECKING to "checking", VoiceAvailability.LOCAL to "onDevice",
                VoiceAvailability.UNAVAILABLE to "unavailable")) {
                compose.runOnIdle { availability = state }
                compose.onNodeWithText(TalkWords.forLanguage(ui).text("voice.$key")).assertExists()
                compose.onNodeWithTag("voice-consent").assertDoesNotExist()
                if (state == VoiceAvailability.UNAVAILABLE) compose.onNodeWithTag("voice-enabled").assertDoesNotExist()
            }
        }
    }
}
