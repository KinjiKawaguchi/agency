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
class VoiceServicePaneTest {
    @get:Rule val compose = createComposeRule()

    @Test fun `same label on another package asks for agreement again in both languages`() {
        var ui by mutableStateOf("en")
        var service by mutableStateOf(VoiceService("example.first", "Example Speech"))
        var choices by mutableStateOf(VoiceChoices(japaneseMode = VoiceMode.SERVICE, englishMode = VoiceMode.SERVICE))
        compose.setContent { InboxTheme { VoiceSettingsPane(choices, VoiceAvailability.BOTH,
            TalkWords.forLanguage(ui), ui, {}, {}, { choices = choices.agree(it, service.packageName) }, {}, service = service) } }
        for (language in listOf("en", "ja")) {
            compose.runOnIdle { ui = language; service = VoiceService("example.first", "Example Speech") }
            val agree = if (ui == "ja") "同意する" else "Agree"
            compose.onNodeWithText(agree).performScrollTo().performClick()
            compose.onNodeWithText(agree).assertDoesNotExist()
            compose.runOnIdle { service = VoiceService("example.other", "Example Speech") }
            compose.onNodeWithText(agree).assertExists().assertIsEnabled()
            compose.runOnIdle { assertFalse(choices.consented(choices.spokenLanguage(ui), service.packageName)) }
            compose.onNodeWithText(agree).performScrollTo().performClick()
            compose.onNodeWithText(agree).assertDoesNotExist()
        }
    }

    @Test fun `an app label is displayed as literal printable text and missing labels are omitted`() {
        var service by mutableStateOf(VoiceService("example.speech", "<b>Speech</b>\n\u202E"))
        compose.setContent { InboxTheme { VoiceSettingsPane(VoiceChoices(), VoiceAvailability.BOTH,
            TalkWords.forLanguage("en"), "en", {}, {}, {}, {}, service = service) } }
        compose.onNodeWithText("Default speech recognition service (<b>Speech</b>??)").assertExists()
        compose.runOnIdle { service = VoiceService("example.speech") }
        compose.onNodeWithText("Default speech recognition service").assertExists()
        compose.onNodeWithText("Unknown", substring = true).assertDoesNotExist()
    }
}
